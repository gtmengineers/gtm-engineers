//! From a keyword plan to Google Ads (Node `pipeline/ads/push.ts`). Three steps the person starts and reviews:
//!   1 Write the ads: one responsive search ad per ad group, by the AI (skill rsa), Google's limits checked.
//!   2 Make the pages: one landing page per ad group in the page builder (drafts, kept off Google search).
//!   3 Create in Google Ads: budgets, campaigns (paused, Search only, people in the country), ad groups, keywords
//!     (phrase and exact), the ads and the negatives, in one all-or-nothing request after a dry run.
//! Plus Google's own forecast for the plan.

use super::plan::{Ad, Group, Inputs, Plan, place};
use super::{Gads, google, now_iso, sv};
use crate::toolkit::js::{self, jnum, round};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("[{}]+", js::WS)).expect("re"));
static BAD_KW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[!@%^*()={};~`<>?\\|]").expect("re"));

/// `String(s ?? "").replace(/\s+/g, " ").trim().slice(0, n)`.
fn clip(v: &Value, n: usize) -> String {
    js::slice(js::trim(&WS.replace_all(&sv(v), " ")), n)
}
/// A keyword as Google takes it: its forbidden signs out, one space between words.
pub fn clean_keyword(s: &str) -> String {
    js::trim(&WS.replace_all(&BAD_KW.replace_all(s, " "), " ")).to_owned()
}
fn groups(p: &Plan) -> Vec<(&super::plan::Campaign, &Group)> {
    p.campaigns
        .iter()
        .flat_map(|c| c.ad_groups.iter().map(move |g| (c, g)))
        .collect()
}
fn page_url(p: &Plan, name: &str) -> String {
    p.pages.as_ref().map_or(String::new(), |ps| {
        sv(&ps.get(name).cloned().unwrap_or_default()["url"])
    })
}

/// The ads brief for the AI (only the named groups when `only` is given).
pub fn ads_brief(p: &Plan, i: &Inputs, only: Option<&[String]>) -> String {
    let mut parts: Vec<String> = vec![
        format!("company: {} ({})", i.brand, i.site),
        format!("sells: {}", i.sells),
        format!("buyers: {}", i.icp),
        format!("country: {}", i.country),
        String::new(),
    ];
    for (c, g) in groups(p) {
        if only.is_some_and(|o| !o.contains(&g.name)) {
            continue;
        }
        let landing = if !g.landing.is_empty() {
            g.landing.clone()
        } else {
            let u = page_url(p, &g.name);
            if u.is_empty() {
                format!("https://{}", i.site)
            } else {
                u
            }
        };
        parts.push(
            [
                format!("## Ad group: {}", g.name),
                format!("campaign: {}", c.name),
                format!("promise: {}", g.promise),
                format!("keywords: {}", g.keywords.join(", ")),
                format!("landing page: {landing}"),
                String::new(),
            ]
            .join("\n"),
        );
    }
    parts.join("\n")
}

/// What came back, cut to Google's hard limits: 15 headlines ≤30, 4 descriptions ≤90, paths ≤15, no "!" in headlines.
pub fn parse_ads(out: &Value, p: &Plan) -> Vec<Ad> {
    let names: Vec<(String, String)> = groups(p)
        .iter()
        .map(|(_, g)| (g.name.to_lowercase(), g.name.clone()))
        .collect();
    let name_of = |s: &str| {
        names
            .iter()
            .rev()
            .find(|n| n.0 == s)
            .map(|n| n.1.clone())
            .unwrap_or_default()
    };
    out["ads"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|a| {
            let mut hs: Vec<String> = vec![];
            for h in a["headlines"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
            {
                let h = clip(h, 200).replace('!', "");
                if !h.is_empty() && h.encode_utf16().count() <= 30 && !hs.contains(&h) {
                    hs.push(h);
                }
            }
            hs.truncate(15);
            let ds: Vec<String> = a["descriptions"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .map(|d| clip(d, 200))
                .filter(|d| !d.is_empty() && d.encode_utf16().count() <= 90)
                .take(4)
                .collect();
            Ad {
                ad_group: name_of(&clip(&a["adGroup"], 80).to_lowercase()),
                headlines: hs,
                descriptions: ds,
                path1: WS.replace_all(&clip(&a["path1"], 15), "-").into_owned(),
                path2: WS.replace_all(&clip(&a["path2"], 15), "-").into_owned(),
            }
        })
        .filter(|a| !a.ad_group.is_empty() && a.headlines.len() >= 3 && a.descriptions.len() >= 2)
        .collect()
}

/// The operations for one request: temporary ids (negative numbers) tie budgets, campaigns, ad groups and ads.
pub fn operations(
    account: &str,
    p: &Plan,
    i: &Inputs,
    daily_budget: f64,
    tag: &str,
) -> (Vec<Value>, Value) {
    let mut ops: Vec<Value> = vec![];
    let mut tmp: i64 = -1;
    let mut rn = |kind: &str| {
        let r = format!("customers/{account}/{kind}/{tmp}");
        tmp -= 1;
        r
    };
    let (mut nc, mut ng, mut nk, mut na, mut nn) = (0, 0, 0, 0, 0);
    let url_for = |g: &Group| {
        if !g.landing.is_empty() {
            return g.landing.clone();
        }
        let u = page_url(p, &g.name);
        if u.is_empty() {
            format!("https://{}", i.site)
        } else {
            u
        }
    };
    let kw_ok = |k: &str| {
        k.encode_utf16().count() <= 80 && WS.split(k).count() <= 10 && !BAD_KW.is_match(k)
    };
    // Account-wide negatives go in one shared negative keyword list every campaign uses (as Google's own ads tool
    // does): one place to edit them later in Google Ads, instead of a copy per campaign.
    let shared: Vec<_> = p
        .negatives
        .iter()
        .filter(|n| n.level == "account")
        .collect();
    let mut set: Option<String> = None;
    if shared.iter().any(|n| kw_ok(&n.text)) {
        let s = rn("sharedSets");
        ops.push(json!({ "sharedSetOperation": { "create": { "resourceName": s, "name": js::slice(&format!("Negatives · {tag}"), 255), "type": "NEGATIVE_KEYWORDS" } } }));
        for n in shared.iter().filter(|n| kw_ok(&n.text)) {
            ops.push(json!({ "sharedCriterionOperation": { "create": { "sharedSet": s, "keyword": { "text": n.text, "matchType": if n.match_ == "exact" { "EXACT" } else { "PHRASE" } } } } }));
            nn += 1;
        }
        set = Some(s);
    }
    for c in &p.campaigns {
        let budget = rn("campaignBudgets");
        let camp = rn("campaigns");
        let name = format!("{} · {tag}", c.name);
        ops.push(json!({ "campaignBudgetOperation": { "create": { "resourceName": budget, "name": format!("{name} budget"), "amountMicros": js::num_str(round(daily_budget * 1_000_000.)), "deliveryMethod": "STANDARD", "explicitlyShared": false } } }));
        ops.push(json!({ "campaignOperation": { "create": { "resourceName": camp, "name": name, "status": "PAUSED", "advertisingChannelType": "SEARCH", "campaignBudget": budget, "maximizeConversions": {},
            "networkSettings": { "targetGoogleSearch": true, "targetSearchNetwork": false, "targetContentNetwork": false, "targetPartnerSearchNetwork": false },
            "geoTargetTypeSetting": { "positiveGeoTargetType": "PRESENCE" }, "containsEuPoliticalAdvertising": "DOES_NOT_CONTAIN_EU_POLITICAL_ADVERTISING" } } }));
        ops.push(json!({ "campaignCriterionOperation": { "create": { "campaign": camp, "location": { "geoTargetConstant": format!("geoTargetConstants/{}", js::num_str(i.location)) } } } }));
        ops.push(json!({ "campaignCriterionOperation": { "create": { "campaign": camp, "language": { "languageConstant": format!("languageConstants/{}", google::lang_id(&i.lang)) } } } }));
        nc += 1;
        if let Some(s) = &set {
            ops.push(json!({ "campaignSharedSetOperation": { "create": { "campaign": camp, "sharedSet": s } } }));
        }
        for n in p.negatives.iter().filter(|n| n.level == c.name) {
            if kw_ok(&n.text) {
                ops.push(json!({ "campaignCriterionOperation": { "create": { "campaign": camp, "negative": true, "keyword": { "text": n.text, "matchType": if n.match_ == "exact" { "EXACT" } else { "PHRASE" } } } } }));
                nn += 1;
            }
        }
        for g in &c.ad_groups {
            let ag = rn("adGroups");
            ops.push(json!({ "adGroupOperation": { "create": { "resourceName": ag, "name": js::slice(&g.name, 255), "campaign": camp, "status": "ENABLED", "type": "SEARCH_STANDARD" } } }));
            ng += 1;
            for k in g.keywords.iter().filter(|k| kw_ok(k)) {
                for m in ["PHRASE", "EXACT"] {
                    ops.push(json!({ "adGroupCriterionOperation": { "create": { "adGroup": ag, "status": "ENABLED", "keyword": { "text": k, "matchType": m } } } }));
                    nk += 1;
                }
            }
            if let Some(ad) = p
                .ads
                .as_ref()
                .and_then(|a| a.iter().find(|a| a.ad_group == g.name))
            {
                let mut rsa = json!({ "headlines": ad.headlines.iter().map(|t| json!({ "text": t })).collect::<Vec<_>>(), "descriptions": ad.descriptions.iter().map(|t| json!({ "text": t })).collect::<Vec<_>>() });
                if !ad.path1.is_empty() {
                    rsa["path1"] = json!(ad.path1);
                }
                if !ad.path2.is_empty() && !ad.path1.is_empty() {
                    rsa["path2"] = json!(ad.path2);
                }
                ops.push(json!({ "adGroupAdOperation": { "create": { "adGroup": ag, "status": "ENABLED", "ad": { "finalUrls": [url_for(g)], "responsiveSearchAd": rsa } } } }));
                na += 1;
            }
        }
    }
    (
        ops,
        json!({ "campaigns": nc, "adGroups": ng, "keywords": nk, "ads": na, "negatives": nn }),
    )
}

fn from_micros(v: &Value) -> f64 {
    google::micros(v)
}
fn day(n: i64) -> String {
    js::iso((chrono::Utc::now().timestamp_millis() + n * 86_400_000) as f64).unwrap_or_default()
        [..10]
        .to_owned()
}
/// `s.replace(/\b\w/g, (ch) => ch.toUpperCase())`: each word's first letter in capitals.
fn title_words(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_word = false;
    for ch in s.chars() {
        let word = ch.is_ascii_alphanumeric() || ch == '_';
        out.push(if word && !prev_word {
            ch.to_ascii_uppercase()
        } else {
            ch
        });
        prev_word = word;
    }
    out
}
/// How long a check's proposal can be confirmed.
const PROPOSAL_MS: i64 = 30 * 60_000;
/// What a review covered: the changes themselves, without the timestamped names (so the same plan hashes the same).
fn ops_hash(ops: &[Value]) -> String {
    use sha2::Digest;
    static TAG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"GTM Engineers \d{4}-\d{2}-\d{2} \d{2}:\d{2}( [0-9a-f]{6})?").expect("re")
    });
    let text = TAG
        .replace_all(&serde_json::to_string(ops).unwrap_or_default(), "")
        .into_owned();
    hex::encode(sha2::Sha256::digest(text.as_bytes()))[..32].to_owned()
}
/// Any amount from 1 up, in the account's own currency (the check names the amount and warns).
fn budget_ok(b: f64) -> bool {
    b.is_finite() && b >= 1.
}
const BUDGET_ASK: &str = "Type a daily budget per campaign, 1 or more";
/// Said on the approval when the daily budget is far from what the account runs now: over three times its largest
/// running campaign's. `now`: the running campaigns' daily budgets.
pub fn budget_warning(daily: f64, now: &[f64], currency: &str) -> Option<String> {
    let most = now.iter().copied().fold(0., f64::max);
    (most > 0. && daily > most * 3.).then(|| {
        format!(
            "Check the budget: {currency} {} a day per campaign is {} times your largest running campaign ({currency} {} a day)",
            js::num_str(daily),
            js::num_str(round(daily / most)),
            js::num_str(most)
        )
    })
}

impl Gads {
    /// One responsive search ad per ad group by the company's AI; short or missing ads are asked for once more.
    pub async fn write_ads(
        &self,
        company: &str,
        user: &str,
        id: &str,
    ) -> Result<(Plan, Vec<String>), String> {
        let (mut p, i) = self.load_plan(company, id).await?;
        if p.campaigns.is_empty() {
            return Err("Group the keywords into ad groups first".into());
        }
        let w = self
            .writer
            .write(
                company,
                user,
                "rsa",
                "Ad groups to write ads for",
                &ads_brief(&p, &i, None),
            )
            .await?;
        let Some(w) = w.filter(|w| js::truthy(&w.out)) else {
            return Err("Your AI didn't answer · try again".into());
        };
        let mut ads: Vec<Ad> = vec![];
        let set = |ads: &mut Vec<Ad>, a: Ad| match ads.iter_mut().find(|x| x.ad_group == a.ad_group)
        {
            Some(x) => *x = a,
            None => ads.push(a),
        };
        for a in parse_ads(&w.out, &p) {
            set(&mut ads, a);
        }
        let full = |a: Option<&Ad>| {
            a.is_some_and(|a| a.headlines.len() == 15 && a.descriptions.len() == 4)
        };
        let redo: Vec<String> = groups(&p)
            .iter()
            .map(|(_, g)| g.name.clone())
            .filter(|n| !full(ads.iter().find(|a| &a.ad_group == n)))
            .collect();
        if !redo.is_empty() {
            let text = format!(
                "{}\nNote: the last try had lines over Google's limits; count characters, headlines 30 or fewer, descriptions 90 or fewer.",
                ads_brief(&p, &i, Some(&redo))
            );
            let w2 = self
                .writer
                .write(company, user, "rsa", "Ad groups to write ads for", &text)
                .await
                .ok()
                .flatten();
            for a in parse_ads(&w2.map(|w| w.out).unwrap_or_default(), &p) {
                let better = match ads.iter().find(|x| x.ad_group == a.ad_group) {
                    None => true,
                    Some(old) => {
                        a.headlines.len() + a.descriptions.len()
                            > old.headlines.len() + old.descriptions.len()
                    }
                };
                if better {
                    set(&mut ads, a);
                }
            }
        }
        p.ads = Some(
            groups(&p)
                .iter()
                .filter_map(|(_, g)| ads.iter().find(|a| a.ad_group == g.name).cloned())
                .collect(),
        );
        self.store_plan(id, &p).await?;
        Ok((p, w.failed))
    }

    /// A draft page per ad group that has no page on the site (or every group with `all`, or the one `group`).
    pub async fn make_pages(
        &self,
        company: &str,
        id: &str,
        group: Option<&str>,
        all: bool,
        redo: bool,
    ) -> Result<(Plan, usize), String> {
        let (mut p, i) = self.load_plan(company, id).await?;
        let mut pages = p.pages.clone().unwrap_or_default();
        // `redo` replaces the drafts made before (a live page is never touched).
        if redo {
            let names: Vec<String> = pages.keys().cloned().collect();
            for name in names {
                let x = pages[&name].clone();
                if x["status"] != "live" && group.is_none_or(|g| g == name) {
                    let _ = self.pages.remove(company, &js::tpl(&x["id"])).await;
                    pages.remove(&name);
                }
            }
        }
        // With an agreed structure every page is built from it.
        let look = p.extra.get("pageLook").filter(|v| v.is_object()).cloned();
        let todo: Vec<(String, String, Vec<String>, String)> = groups(&p)
            .iter()
            .filter(|(_, g)| {
                !pages.get(&g.name).is_some_and(js::truthy)
                    && group.map_or(all || g.landing.is_empty(), |o| g.name == o)
            })
            .take(25)
            .map(|(c, g)| {
                (
                    c.rung.clone(),
                    g.name.clone(),
                    g.keywords.clone(),
                    g.promise.clone(),
                )
            })
            .collect();
        for (rung, name, kws, promise) in &todo {
            let brief = format!(
                "A Google Ads landing page for people searching: {}. The promise: {promise}. {} One job: get them to {}. Headline echoes the search; proof above the fold; one call to action; short form.",
                kws.iter().take(8).cloned().collect::<Vec<_>>().join(", "),
                if rung == "competitor" {
                    "They are comparing alternatives; say plainly what makes us different, without naming the competitor unless we have the customer's yes."
                } else {
                    ""
                },
                if i.sells.is_empty() {
                    "get in touch"
                } else {
                    "start or book a demo"
                }
            );
            let first = kws.first().cloned().unwrap_or_else(|| name.clone());
            let by_keyword = look.as_ref().is_some_and(|l| l["headline"] == "keyword");
            let agreed = match &look {
                Some(l) => {
                    let button = l["button"].as_str().unwrap_or("");
                    format!(
                        " The headline {}.{}",
                        if by_keyword {
                            format!("uses the words people searched (\"{first}\")")
                        } else {
                            format!("says the promise: {promise}")
                        },
                        if button.is_empty() {
                            String::new()
                        } else {
                            format!(" The button says \"{button}\".")
                        }
                    )
                }
                None => String::new(),
            };
            let said = look.as_ref().map(|_| {
                js::slice(
                    &if by_keyword {
                        title_words(&first)
                    } else {
                        promise.clone()
                    },
                    90,
                )
            });
            let made = self
                .pages
                .create(
                    company,
                    &format!("{name} · Google Ads"),
                    &js::slice(&format!("{brief}{agreed}"), 1200),
                    look.as_ref(),
                    said.as_deref(),
                )
                .await?;
            pages.insert(
                name.clone(),
                json!({ "id": made, "url": "", "status": "draft" }),
            );
        }
        p.pages = Some(pages);
        self.store_plan(id, &p).await?;
        Ok((p, todo.len()))
    }

    /// Fresh status and address of each page (live pages have an address).
    pub async fn refresh_pages(&self, company: &str, id: &str) -> Result<Plan, String> {
        let (mut p, _) = self.load_plan(company, id).await?;
        if let Some(pages) = p.pages.as_mut() {
            let names: Vec<String> = pages.keys().cloned().collect();
            for name in names {
                let x = pages[&name].clone();
                if let Ok((url, status)) = self.pages.url(company, &js::tpl(&x["id"])).await {
                    let mut y = x.as_object().cloned().unwrap_or_default();
                    y.insert("url".into(), json!(url));
                    y.insert("status".into(), json!(status));
                    pages.insert(name, Value::Object(y));
                }
            }
        }
        self.store_plan(id, &p).await?;
        Ok(p)
    }

    /// Google's own forecast for the plan: one call per campaign, Maximize clicks at the daily budget, the next 30
    /// days, every keyword as phrase and exact. Read-only.
    pub async fn forecast_plan(
        &self,
        company: &str,
        id: &str,
        account: Option<&str>,
        daily_budget: f64,
    ) -> Result<Plan, String> {
        let accts: Vec<_> = self
            .conn
            .picked_accounts(company)
            .await
            .into_iter()
            .filter(|x| !x.manager)
            .collect();
        let Some(a) = accts
            .iter()
            .find(|x| Some(x.id.as_str()) == account)
            .or(accts.first())
            .cloned()
        else {
            return Err("Connect Google Ads to see Google's forecast".into());
        };
        if !budget_ok(daily_budget) {
            return Err(BUDGET_ASK.into());
        }
        let (mut p, i) = self.load_plan(company, id).await?;
        if p.campaigns.is_empty() {
            return Err("Organize your keywords into ad groups first".into());
        }
        let Some((_, geo, ..)) = place(&i.country) else {
            return Err("This plan has no country. Make it again and pick one".into());
        };
        let login = (!a.via.is_empty() && a.via != a.id).then_some(a.via.as_str());
        let kw_ok = |k: &str| k.encode_utf16().count() <= 80 && WS.split(k).count() <= 10;
        let mut out: Vec<Value> = vec![];
        let mut sums = (0., 0.);
        for c in &p.campaigns {
            let body = json!({ "campaign": { "geoTargetConstants": [format!("geoTargetConstants/{geo}")], "languageConstants": [format!("languageConstants/{}", google::lang_id(&i.lang))],
                "biddingStrategy": { "maximizeClicksBiddingStrategy": { "dailyTargetSpendMicros": js::num_str(round(daily_budget * 1_000_000.)) } },
                "adGroups": c.ad_groups.iter().map(|g| json!({ "keywords": g.keywords.iter().filter(|t| kw_ok(t)).flat_map(|t| [json!({ "text": t, "matchType": "PHRASE" }), json!({ "text": t, "matchType": "EXACT" })]).collect::<Vec<_>>() })).collect::<Vec<_>>() },
                "forecastPeriod": { "startDate": day(1), "endDate": day(30) } });
            match self.conn.gads(company, reqwest::Method::POST, &format!("/customers/{}:generateKeywordForecastMetrics", a.id), Some(&body), login).await {
                Ok(res) => {
                    let m = &res["campaignForecastMetrics"];
                    let clicks = round(js::to_number(&m["clicks"]));
                    let cost = from_micros(&m["costMicros"]);
                    let cpc = if !m["averageCpcMicros"].is_null() {
                        jnum(from_micros(&m["averageCpcMicros"]))
                    } else if clicks != 0. {
                        jnum(round((cost / clicks) * 100.) / 100.)
                    } else {
                        Value::Null
                    };
                    sums.0 += clicks;
                    sums.1 += cost;
                    out.push(json!({ "name": c.name, "clicks": jnum(clicks), "cost": jnum(cost), "cpc": cpc }));
                }
                Err(e) => out.push(json!({ "name": c.name, "clicks": 0, "cost": 0, "cpc": null, "error": format!("Google said: {}", js::slice(&e.message, 160)) })),
            }
        }
        let clicks = sums.0;
        let cost = round(sums.1 * 100.) / 100.;
        let cpc = if clicks != 0. {
            jnum(round((cost / clicks) * 100.) / 100.)
        } else {
            Value::Null
        };
        p.extra.insert(
            "forecast".into(),
            json!({ "at": now_iso(), "dailyBudget": jnum(daily_budget), "days": 30, "account": a.id, "total": { "clicks": jnum(clicks), "cost": jnum(cost), "cpc": cpc }, "campaigns": out }),
        );
        self.store_plan(id, &p).await?;
        Ok(p)
    }

    /// Creates the plan in the picked ad account as paused drafts: a dry run (validateOnly) first, then all or
    /// nothing. Returns `{ result, counts, dryRun }`.
    #[allow(clippy::too_many_arguments)]
    pub async fn push_to_google(
        &self,
        company: &str,
        id: &str,
        account: &str,
        daily_budget: f64,
        dry_run: bool,
        confirm: Option<&str>,
        actor: Option<&str>,
    ) -> Result<Value, String> {
        let Some(a) = self
            .conn
            .picked_accounts(company)
            .await
            .into_iter()
            .find(|x| x.id == account && !x.manager)
        else {
            return Err("Pick one of your ad accounts".into());
        };
        if !budget_ok(daily_budget) {
            return Err(BUDGET_ASK.into());
        }
        let (mut p, i) = self.load_plan(company, id).await?;
        if p.campaigns.is_empty() {
            return Err("Group the keywords into ad groups first".into());
        }
        // The names carry a marker that is fixed when the changes are checked (the proposal keeps it), so a create
        // whose answer was lost can be found in Google Ads by it before anything is created again.
        let token: String = uuid::Uuid::new_v4().simple().to_string()[..24].to_owned();
        let tag = match p.extra.get("proposal").and_then(|pr| pr["tag"].as_str()) {
            Some(t) if !dry_run && !t.is_empty() => t.to_owned(),
            _ => format!(
                "GTM Engineers {} {}",
                now_iso()[..16].replace('T', " "),
                &token[..6]
            ),
        };
        let (ops, counts) = operations(&a.id, &p, &i, daily_budget, &tag);
        let login = (!a.via.is_empty() && a.via != a.id).then_some(a.via.as_str());
        let path = format!("/customers/{}/googleAds:mutate", a.id);
        let actor = actor.unwrap_or("app");
        let hash = ops_hash(&ops);
        let n_ops = ops.len();
        // Every call to Google Ads leaves a line: who, which account, what kind, how many changes, whether it worked.
        let send = |validate: bool| {
            let body = json!({ "mutateOperations": ops, "partialFailure": false, "validateOnly": validate });
            let path = path.clone();
            let counts = counts.clone();
            let account = a.id.clone();
            async move {
                let r = self
                    .conn
                    .gads(company, reqwest::Method::POST, &path, Some(&body), login)
                    .await;
                let tool = if validate {
                    "google_ads.check_drafts"
                } else {
                    "google_ads.create_paused_drafts"
                };
                let mut input = Map::new();
                input.insert("account".into(), json!(account));
                input.insert("validateOnly".into(), json!(validate));
                input.insert("dailyBudget".into(), jnum(daily_budget));
                input.insert("operations".into(), json!(n_ops));
                match &r {
                    Ok(_) => {
                        if let Some(o) = counts.as_object() {
                            input.extend(o.clone());
                        }
                    }
                    Err(e) => {
                        input.insert("error".into(), json!(js::slice(&e.message, 300)));
                    }
                }
                let _ = sqlx::query("insert into action_audit (workspace_id, actor, via, tool, writes, ok, input) values ($1::uuid, $2, 'app:ads', $3, $4, $5, $6::jsonb)")
                    .bind(company)
                    .bind(actor)
                    .bind(tool)
                    .bind(!validate)
                    .bind(r.is_ok())
                    .bind(Value::Object(input))
                    .execute(&self.db)
                    .await;
                r
            }
        };
        // Propose, then confirm: creating needs the check's token, the same account and budget, the same changes.
        if !dry_run {
            let pr = p.extra.get("proposal").filter(|v| v.is_object());
            let Some(pr) =
                pr.filter(|pr| confirm.is_some_and(|c| !c.is_empty() && pr["token"] == c))
            else {
                return Err("Check the changes first, then create them".into());
            };
            if pr["account"] != a.id.as_str() || pr["dailyBudget"].as_f64() != Some(daily_budget) {
                return Err("The account or budget changed since you checked. Check again.".into());
            }
            if pr["hash"] != hash.as_str() {
                return Err("The plan changed since you checked. Check again.".into());
            }
            let at = chrono::DateTime::parse_from_rfc3339(pr["at"].as_str().unwrap_or(""))
                .map(|d| d.timestamp_millis())
                .unwrap_or(0);
            if chrono::Utc::now().timestamp_millis() - at > PROPOSAL_MS {
                return Err("That check is over 30 minutes old. Check again.".into());
            }
        }
        if let Err(e) = send(true).await {
            return Err(format!(
                "Google checked the drafts and said: {}",
                js::slice(&e.message, 200)
            ));
        }
        if dry_run {
            let at = now_iso();
            let currency = if a.currency.is_empty() {
                "USD"
            } else {
                a.currency.as_str()
            };
            // What the account runs now, to say when this is much more. A read that fails only leaves the line out.
            let running: Vec<f64> = self
                .conn
                .search(company, &a.id, "SELECT campaign.id, campaign_budget.amount_micros FROM campaign WHERE campaign.status = 'ENABLED'", Some(&a.via))
                .await
                .map(|rows| {
                    rows.iter()
                        .map(|r| from_micros(&r["campaignBudget"]["amountMicros"]))
                        .collect()
                })
                .unwrap_or_default();
            let warning = budget_warning(daily_budget, &running, currency);
            p.extra.insert(
                "proposal".into(),
                json!({ "token": token, "hash": hash, "account": a.id, "dailyBudget": jnum(daily_budget), "at": at, "tag": tag }),
            );
            self.store_plan(id, &p).await?;
            return Ok(
                json!({ "result": p.json(), "counts": counts, "dryRun": true,
                "proposal": { "token": token, "at": at, "account": a.id, "accountName": a.name, "dailyBudget": jnum(daily_budget), "currency": currency, "perDay": jnum(daily_budget * p.campaigns.len() as f64), "warning": warning, "counts": counts } }),
            );
        }
        // The confirmed proposal is consumed into one claim before Google is asked: a second window, a
        // retry after a lost answer or a restart finds the claim, never a second batch.
        let confirm = confirm.unwrap_or_default();
        let key = gtm_db::effects::Key::new(company, "gads.push", id, confirm);
        let what = format!(
            "Create {} paused campaign(s) in Google Ads",
            p.campaigns.len()
        );
        let claim = {
            let mut tx = self.db.begin().await.map_err(|e| e.to_string())?;
            // The plan row is held while the claim is made: two windows confirming one proposal go one at a time.
            let cur: Option<Option<Value>> = sqlx::query_scalar(
                "select result from ads_keyword_plans where id::text = $1 and company_id = $2 for update",
            )
            .bind(id)
            .bind(company)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
            let live = cur.flatten().unwrap_or(Value::Null);
            let c = gtm_db::effects::claim_in(
                &mut tx,
                &key,
                &gtm_db::effects::Who::approval(None, format!("gads.proposal:{confirm}")),
                &what,
                &json!({ "account": a.id, "dailyBudget": jnum(daily_budget), "hash": hash, "tag": tag }),
            )
            .await
            .map_err(|e| e.to_string())?;
            if matches!(c, gtm_db::effects::Claim::Go(_)) && live["proposal"]["token"] != confirm {
                // Consumed meanwhile by a create that finished (its claim answers below on the next try).
                return Err("Check the changes first, then create them".into());
            }
            tx.commit().await.map_err(|e| e.to_string())?;
            c
        };
        let ticket = match claim {
            gtm_db::effects::Claim::Go(t) => t,
            gtm_db::effects::Claim::Done(_) => {
                let (p, _) = self.load_plan(company, id).await?;
                return Ok(
                    json!({ "result": p.json(), "counts": counts, "dryRun": false, "already": true }),
                );
            }
            gtm_db::effects::Claim::Busy(_) => {
                return Err("These drafts are being created in Google Ads right now".into());
            }
            gtm_db::effects::Claim::Uncertain(s) => {
                // Reconcile: Google's create is all or nothing, so the marked campaigns are there or nothing is.
                let tag = s.input["tag"].as_str().map_or(tag.clone(), str::to_owned);
                let q = format!(
                    "SELECT campaign.resource_name, campaign.name FROM campaign WHERE campaign.name LIKE '%{}'",
                    tag.replace(['\'', '\\', '%', '_'], "")
                );
                let found = self
                    .conn
                    .gads(
                        company,
                        reqwest::Method::POST,
                        &format!("/customers/{}/googleAds:search", a.id),
                        Some(&json!({ "query": q })),
                        login,
                    )
                    .await;
                let Ok(found) = found else {
                    return Err("Google may already have created these drafts (the answer was lost). Check Google Ads first: Work has the card to say what happened.".into());
                };
                let made: Vec<String> = found["results"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|x| x["campaign"]["resourceName"].as_str().map(str::to_owned))
                    .collect();
                if made.is_empty() {
                    let _ = gtm_db::effects::settle_not_found(&self.db, company, &s.id).await;
                    return Err("Google didn't create them (checked). Check the changes again, then create them.".into());
                }
                let _ = gtm_db::effects::settle_found(
                    &self.db,
                    company,
                    &s.id,
                    made.first().map(String::as_str),
                    &json!({ "campaigns": made }),
                )
                .await;
                p.extra.remove("proposal");
                self.record_push(id, &mut p, &a.id, &a.name, &tag, &made, &counts)
                    .await?;
                return Ok(
                    json!({ "result": p.json(), "counts": counts, "dryRun": false, "already": true }),
                );
            }
        };
        let res = match send(false).await {
            Ok(r) => r,
            Err(e) => {
                let f = gtm_db::effects::Fail::from_http(e.status, e.message.clone());
                let _ = gtm_db::effects::failed(&self.db, &ticket, &f).await;
                if f.is_uncertain() {
                    return Err(format!(
                        "Google may have created these drafts already (no clear answer: {}). Check Google Ads first: Create again looks for them before doing anything.",
                        js::slice(&e.message, 160)
                    ));
                }
                return Err(e.message);
            }
        };
        let made: Vec<String> = res["mutateOperationResponses"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter_map(|x| {
                x["campaignResult"]["resourceName"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            })
            .collect();
        let _ = gtm_db::effects::done(
            &self.db,
            &ticket,
            made.first().map(String::as_str),
            &json!({ "campaigns": made, "counts": counts }),
        )
        .await;
        p.extra.remove("proposal");
        self.record_push(id, &mut p, &a.id, &a.name, &tag, &made, &counts)
            .await?;
        Ok(json!({ "result": p.json(), "counts": counts, "dryRun": false }))
    }

    /// The plan remembers what was created where.
    #[allow(clippy::too_many_arguments)]
    async fn record_push(
        &self,
        id: &str,
        p: &mut Plan,
        account: &str,
        account_name: &str,
        tag: &str,
        made: &[String],
        counts: &Value,
    ) -> Result<(), String> {
        let (a_id, a_name) = (account, account_name);
        let pushed = json!({ "account": a_id, "accountName": a_name, "at": now_iso(),
            "campaigns": p.campaigns.iter().enumerate().map(|(n, c)| json!({ "name": format!("{} · {tag}", c.name), "resource": made.get(n).cloned().unwrap_or_default() })).collect::<Vec<_>>(), "counts": counts });
        let mut list = p
            .extra
            .get("pushed")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        list.push(pushed);
        p.extra.insert("pushed".into(), Value::Array(list));
        self.store_plan(id, p).await
    }
}

#[cfg(test)]
mod budget_tests {
    use super::*;

    #[test]
    fn no_maximum_and_a_warning_far_above_todays_budgets() {
        assert!(budget_ok(1.) && budget_ok(250_000.));
        assert!(!budget_ok(0.5) && !budget_ok(f64::NAN) && !budget_ok(f64::INFINITY));
        assert_eq!(budget_warning(60., &[20., 40.], "INR"), None);
        assert_eq!(budget_warning(500., &[], "INR"), None);
        let w = budget_warning(500., &[20., 50.], "INR").expect("ten times");
        assert!(
            w.contains("INR 500 a day") && w.contains("10 times") && w.contains("INR 50"),
            "{w}"
        );
    }
}
