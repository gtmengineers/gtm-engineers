//! Blocking searches in Google Ads (negative keywords) on running campaigns: found in what people typed before they
//! clicked, put to the person as one list, added after one yes, and taken out again with Undo.
//!
//! Google is asked twice: once to check the whole list (`validateOnly`), then to add it, all or nothing. What's already
//! blocked is left out first, so a second try can't add anything twice.
use super::push::clean_keyword;
use crate::toolkit::js;
use gtm_connections::google_ads::{AdAccount, GoogleAds};
use gtm_db::effects::{self, Fail, Key, Who};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::{BTreeMap, HashSet};

/// Google's own limits for one negative keyword.
const MAX_CHARS: usize = 80;
const MAX_WORDS: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Search {
    pub text: String,
    /// The whole search only (exact), or any search with these words in this order (phrase).
    pub exact: bool,
}

/// One campaign that gets blocked searches.
#[derive(Debug, Clone)]
pub struct Campaign {
    pub account: AdAccount,
    pub id: String,
    pub name: String,
    pub add: Vec<Search>,
}

/// What a yes would do.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub campaigns: Vec<Campaign>,
    /// Already blocked everywhere it would go.
    pub already: Vec<String>,
    /// Google can't take these (too long, or nothing left once its forbidden signs are gone).
    pub cannot: Vec<String>,
    /// Keywords they bid on that these would stop.
    pub own_keywords: Vec<String>,
}

/// The searches asked for, cleaned: `[{search, match: exact | phrase}]` or plain words.
pub fn searches(v: &Value) -> (Vec<Search>, Vec<String>) {
    let (mut out, mut cannot, mut seen) = (vec![], vec![], HashSet::new());
    for x in v.as_array().into_iter().flatten() {
        let raw = x.as_str().or_else(|| x["search"].as_str()).unwrap_or("");
        if js::trim(raw).is_empty() {
            continue;
        }
        let text = clean_keyword(raw).to_lowercase();
        if text.is_empty()
            || text.chars().count() > MAX_CHARS
            || text.split_whitespace().count() > MAX_WORDS
        {
            cannot.push(raw.to_owned());
            continue;
        }
        let s = Search {
            text,
            exact: x["match"] != "phrase",
        };
        if seen.insert(s.clone()) {
            out.push(s);
        }
    }
    (out, cannot)
}

/// Does this block stop that search?
fn stops(b: &Search, search: &str) -> bool {
    let s = search.to_lowercase();
    if b.exact {
        return s == b.text;
    }
    format!(" {s} ").contains(&format!(" {} ", b.text))
}

fn words(v: &Value) -> String {
    v.as_str().unwrap_or("").to_lowercase()
}
fn plain(e: &gtm_connections::google_ads::GadsError) -> String {
    if e.google {
        gtm_connections::google_ads::plain_google(e)
    } else {
        e.message.clone()
    }
}

/// Where each search goes: the running campaigns it was seen in; one never seen goes to every running campaign.
pub async fn plan(
    db: &PgPool,
    g: &GoogleAds,
    co: &str,
    list: &[Search],
    cannot: Vec<String>,
) -> Result<Plan, String> {
    let accounts: Vec<AdAccount> = g
        .picked_accounts(co)
        .await
        .into_iter()
        .filter(|a| !a.manager)
        .collect();
    if accounts.is_empty() {
        return Err("Google Ads isn't connected yet, or no ad account is picked".into());
    }
    let seen: Vec<(String, String)> = sqlx::query_as(
        "select distinct dims->>'campaign', dims->>'term' from wh.metrics_daily
          where company_id = $1::uuid and source = 'google_ads' and metric = 'term_clicks' and day > current_date - 95",
    )
    .bind(co)
    .fetch_all(db)
    .await
    .map_err(|e| {
        eprintln!("[gads] {e}");
        "Couldn't read your searches. Try again".to_owned()
    })?;
    let mut p = Plan {
        cannot,
        ..Plan::default()
    };
    let (mut placed, mut added) = (HashSet::new(), HashSet::new());
    for a in accounts {
        let read = |q: &'static str| {
            let a = a.clone();
            async move {
                g.search(co, &a.id, q, Some(&a.via))
                    .await
                    .map_err(|e| plain(&e))
            }
        };
        // Only campaigns that take blocked searches: Search and Shopping.
        let running = read("SELECT campaign.id, campaign.name FROM campaign WHERE campaign.status = 'ENABLED' AND campaign.advertising_channel_type IN ('SEARCH', 'SHOPPING')").await?;
        let had = read("SELECT campaign.id, campaign_criterion.keyword.text, campaign_criterion.keyword.match_type FROM campaign_criterion WHERE campaign_criterion.negative = TRUE AND campaign_criterion.type = 'KEYWORD' AND campaign.status = 'ENABLED'").await?;
        let own = read("SELECT campaign.id, ad_group_criterion.keyword.text FROM ad_group_criterion WHERE ad_group_criterion.type = 'KEYWORD' AND ad_group_criterion.negative = FALSE AND ad_group_criterion.status = 'ENABLED' AND ad_group.status = 'ENABLED' AND campaign.status = 'ENABLED'").await?;
        let had: HashSet<(String, String, bool)> = had
            .iter()
            .map(|r| {
                let k = &r["campaignCriterion"]["keyword"];
                (
                    js::tpl(&r["campaign"]["id"]),
                    words(&k["text"]),
                    k["matchType"] == "EXACT",
                )
            })
            .collect();
        for r in &running {
            let id = js::tpl(&r["campaign"]["id"]);
            let mut add = vec![];
            for s in list {
                let here = seen.iter().any(|(c, t)| *c == id && stops(s, t));
                let anywhere = seen.iter().any(|(_, t)| stops(s, t));
                if anywhere && !here {
                    continue;
                }
                placed.insert(s.clone());
                if had.contains(&(id.clone(), s.text.clone(), s.exact)) {
                    continue;
                }
                added.insert(s.clone());
                for k in &own {
                    let kw = words(&k["adGroupCriterion"]["keyword"]["text"]);
                    if js::tpl(&k["campaign"]["id"]) == id
                        && stops(s, &kw)
                        && !p.own_keywords.contains(&kw)
                    {
                        p.own_keywords.push(kw);
                    }
                }
                add.push(s.clone());
            }
            if !add.is_empty() {
                p.campaigns.push(Campaign {
                    account: a.clone(),
                    id,
                    name: words_kept(&r["campaign"]["name"]),
                    add,
                });
            }
        }
    }
    p.already = placed.difference(&added).map(|s| s.text.clone()).collect();
    p.already.sort();
    Ok(p)
}
fn words_kept(v: &Value) -> String {
    js::slice(v.as_str().unwrap_or(""), 120)
}

async fn mutate(
    g: &GoogleAds,
    co: &str,
    a: &AdAccount,
    ops: &[Value],
    check: bool,
) -> Result<Value, Fail> {
    let login = (!a.via.is_empty() && a.via != a.id).then_some(a.via.as_str());
    let body = json!({ "mutateOperations": ops, "partialFailure": false, "validateOnly": check });
    g.gads(
        co,
        reqwest::Method::POST,
        &format!("/customers/{}/googleAds:mutate", a.id),
        Some(&body),
        login,
    )
    .await
    .map_err(|e| Fail::from_http(e.status, plain(&e)))
}

impl Plan {
    /// How many different searches would be added.
    pub fn count(&self) -> usize {
        self.campaigns
            .iter()
            .flat_map(|c| &c.add)
            .collect::<HashSet<_>>()
            .len()
    }
}

/// Add them. Answers how many were added, where, and what Undo needs.
pub async fn block(
    db: &PgPool,
    g: &GoogleAds,
    co: &str,
    who: &Who,
    card: &str,
    p: &Plan,
) -> Result<Value, String> {
    let mut by: BTreeMap<String, (AdAccount, Vec<Value>, Vec<String>)> = BTreeMap::new();
    for c in &p.campaigns {
        let e = by
            .entry(c.account.id.clone())
            .or_insert_with(|| (c.account.clone(), vec![], vec![]));
        for s in &c.add {
            e.1.push(json!({ "campaignCriterionOperation": { "create": {
                "campaign": format!("customers/{}/campaigns/{}", c.account.id, c.id), "negative": true,
                "keyword": { "text": s.text, "matchType": if s.exact { "EXACT" } else { "PHRASE" } } } } }));
        }
        e.2.push(c.name.clone());
    }
    if by.is_empty() {
        return Err("Nothing to add: these searches are already blocked".into());
    }
    // Every account's list is checked before anything is added in any of them.
    for (a, ops, _) in by.values() {
        mutate(g, co, a, ops, true)
            .await
            .map_err(|f| format!("Google checked the list and said: {}", f.why()))?;
    }
    let (mut undo, mut names, mut again) = (vec![], vec![], true);
    for (id, (a, ops, cs)) in &by {
        let key = Key::new(
            co,
            "gads.block",
            id,
            format!("{card}:{}", Key::content_revision(&json!(ops))),
        );
        let what = format!("Block {} searches in Google Ads", ops.len());
        let act = effects::act(
            db,
            &key,
            who,
            &what,
            &json!({ "account": id, "operations": ops }),
            |_| async move {
                let r = mutate(g, co, a, ops, false).await?;
                let made: Vec<String> = r["mutateOperationResponses"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|x| {
                        x["campaignCriterionResult"]["resourceName"]
                            .as_str()
                            .map(str::to_owned)
                    })
                    .collect();
                if made.len() != ops.len() {
                    return Err(Fail::Uncertain(
                        "Google's answer didn't name what it added".into(),
                    ));
                }
                Ok((made.first().cloned(), json!({ "made": made })))
            },
        )
        .await
        .map_err(|e| {
            eprintln!("[gads] {e}");
            "Couldn't save this. Nothing was changed".to_owned()
        })?;
        again &= matches!(act, effects::Act::Already(_));
        match act.out() {
            Some((_, v)) => {
                undo.push(json!({ "account": id, "made": v["made"] }));
                names.extend(cs.clone());
            }
            // One account's searches went in before another's didn't: said, and what went in can be undone.
            None if !undo.is_empty() => {
                return Ok(json!({ "undo": undo, "campaigns": names, "failed": act.why() }));
            }
            None => return Err(act.why()),
        }
    }
    // The same yes a second time: it was done then.
    Ok(json!({ "undo": undo, "campaigns": names, "again": again }))
}

/// Take them out again.
pub async fn unblock(
    db: &PgPool,
    g: &GoogleAds,
    co: &str,
    who: &Who,
    change: &str,
    undo: &Value,
) -> Result<usize, String> {
    let picked = g.picked_accounts(co).await;
    let mut n = 0;
    for u in undo.as_array().into_iter().flatten() {
        let id = u["account"].as_str().unwrap_or("");
        let Some(a) = picked.iter().find(|a| a.id == id) else {
            return Err("That ad account isn't connected any more: take the searches out in Google Ads, under Negative keywords".into());
        };
        let ops: Vec<Value> = u["made"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| json!({ "campaignCriterionOperation": { "remove": r } }))
            .collect();
        let key = Key::new(co, "gads.unblock", id, change);
        let act = effects::act(
            db,
            &key,
            who,
            "Allow the blocked searches again in Google Ads",
            &json!({ "account": id, "operations": ops }),
            |_| {
                let ops = &ops;
                async move {
                    let r = mutate(g, co, a, ops, false).await?;
                    if r["mutateOperationResponses"].as_array().map_or(0, Vec::len) != ops.len() {
                        return Err(Fail::Uncertain(
                            "Google's answer didn't name what it removed".into(),
                        ));
                    }
                    Ok((None, json!({ "removed": ops.len() })))
                }
            },
        )
        .await
        .map_err(|e| {
            eprintln!("[gads] {e}");
            "Couldn't save this. Nothing was changed".to_owned()
        })?;
        if act.out().is_none() {
            return Err(act.why());
        }
        n += ops.len();
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_block_stops_what_it_says() {
        let e = Search {
            text: "free contract template".into(),
            exact: true,
        };
        assert!(stops(&e, "Free contract template"));
        assert!(!stops(&e, "free contract template word"));
        let p = Search {
            text: "free".into(),
            exact: false,
        };
        assert!(stops(&p, "contract tool free"));
        assert!(!stops(&p, "freelance contract tool"));
    }
    #[test]
    fn the_list_is_cleaned() {
        let (l, no) = searches(
            &json!(["Free  Contract!", { "search": "jobs", "match": "phrase" }, "free contract", "a b c d e f g h i j k", ""]),
        );
        assert_eq!(
            l,
            vec![
                Search {
                    text: "free contract".into(),
                    exact: true
                },
                Search {
                    text: "jobs".into(),
                    exact: false
                }
            ]
        );
        assert_eq!(no, ["a b c d e f g h i j k"]);
    }
}
