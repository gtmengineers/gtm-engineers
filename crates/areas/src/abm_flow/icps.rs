//! Which ICPs an ABM plan, account or campaign is for (the app's `pipeline/abm-flow/icps.ts`). One plan covers
//! many ICPs (`plan.icps`; none picked = every active ICP); each account carries the ICPs it was found for
//! (`account.icps`; none = the plan's first). A company in two ICPs is one account with both, and what's done for it
//! reads both. ICP rows are `{ id, name, fields, archived, … }` as `outbound::icps` gives them.
use super::js::{arr, s, st, truthy};
use crate::outbound::icp_pick::{icp_by_id, resolve_icp};
use crate::outbound::icps::list_icps;
use serde_json::{Value, json};
use sqlx::PgPool;

/// The ICPs the plan covers, in the plan's order; every active ICP when it names none (or only archived ones).
pub async fn plan_icps(db: &PgPool, ws: &str, doc: &Value) -> Vec<Value> {
    let all: Vec<Value> = list_icps(db, ws, false)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|r| !truthy(&r["archived"]))
        .collect();
    let picked: Vec<Value> = arr(&doc["plan"]["icps"])
        .iter()
        .filter_map(|id| all.iter().find(|r| s(&r["id"]) == s(id)).cloned())
        .collect();
    if picked.is_empty() { all } else { picked }
}

/// An account's ICPs: its own labels, else the plan's first ICP, else the workspace's first.
pub async fn account_icps(db: &PgPool, ws: &str, doc: &Value, a: Option<&Value>) -> Vec<Value> {
    let mut own = vec![];
    for id in a.map(|a| arr(&a["icps"])).unwrap_or_default() {
        if let Ok(Some(r)) = icp_by_id(db, ws, &s(id)).await {
            own.push(r);
        }
    }
    if !own.is_empty() {
        return own;
    }
    let first = match plan_icps(db, ws, doc).await.into_iter().next() {
        Some(r) => Some(r),
        None => resolve_icp(db, ws, None).await.ok().flatten(),
    };
    first.into_iter().collect()
}

fn host(v: &str) -> String {
    let v = v.trim().to_lowercase();
    let v = match v.find("://") {
        Some(i) if i > 0 && v[..i].bytes().all(|b| b.is_ascii_lowercase()) => v[i + 3..].to_owned(),
        _ => v,
    };
    let v = v.strip_prefix("www.").unwrap_or(&v);
    v.split(['/', '?', '#', ':'])
        .next()
        .unwrap_or("")
        .to_owned()
}
/// The ICPs of the ABM account with this domain (the plan's first when it isn't an account; the workspace's first
/// ICP when there is no plan).
pub async fn icps_for_domain(db: &PgPool, ws: &str, domain: &str) -> Vec<Value> {
    let Ok((doc, _)) = super::store::load(db, ws).await else {
        return resolve_icp(db, ws, None)
            .await
            .ok()
            .flatten()
            .into_iter()
            .collect();
    };
    let d = host(domain);
    let a = arr(&doc["accounts"])
        .iter()
        .find(|a| host(st(&a["domain"])) == d)
        .cloned();
    account_icps(db, ws, &doc, a.as_ref()).await
}

/// The accounts a campaign reaches: its one account, or every account at its stage (and industry).
pub fn campaign_accounts<'a>(doc: &'a Value, c: &Value) -> Vec<&'a Value> {
    let accs = arr(&doc["accounts"]);
    if truthy(&c["accountId"]) {
        return accs
            .iter()
            .filter(|a| st(&a["id"]) == st(&c["accountId"]))
            .collect();
    }
    accs.iter()
        .filter(|a| {
            st(&a["stage"]) == st(&c["stage"])
                && (!truthy(&c["industry"]) || st(&a["industry"]) == st(&c["industry"]))
        })
        .collect()
}

/// A campaign's ICPs: those of its accounts together; the plan's when it has no accounts yet.
pub async fn campaign_icps(db: &PgPool, ws: &str, doc: &Value, c: &Value) -> Vec<Value> {
    let accs = campaign_accounts(doc, c);
    if accs.is_empty() {
        return plan_icps(db, ws, doc).await;
    }
    let mut out: Vec<Value> = vec![];
    for a in accs {
        for r in account_icps(db, ws, doc, Some(a)).await {
            if let Some(i) = out.iter().position(|x| s(&x["id"]) == s(&r["id"])) {
                out[i] = r;
            } else {
                out.push(r);
            }
        }
    }
    out
}

/// Several ICPs read as one: job titles, industries and countries together; the first offer that's set.
pub fn merged(rows: &[Value]) -> Value {
    let uniq = |k: &str| {
        let mut out: Vec<String> = vec![];
        for r in rows {
            for x in arr(&r["fields"][k]) {
                let t = s(x).trim().to_owned();
                if !t.is_empty() && !out.contains(&t) {
                    out.push(t);
                }
            }
        }
        out
    };
    let offer = rows
        .iter()
        .map(|r| st(&r["fields"]["offer"]).to_owned())
        .find(|o| !o.trim().is_empty());
    let mut m = json!({ "titles": uniq("titles"), "industries": uniq("industries"), "countries": uniq("countries") });
    if let Some(o) = offer {
        m["offer"] = json!(o);
    }
    m
}

/// The first offer an account's ICPs name (the research angle's offer).
pub fn first_offer(rows: &[Value]) -> Option<String> {
    rows.iter()
        .map(|r| st(&r["fields"]["offer"]).trim().to_owned())
        .find(|o| !o.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merged_reads_several_icps_as_one() {
        let rows = vec![
            json!({ "id": "a", "fields": { "titles": ["COO", "CFO"], "industries": ["Legal"], "countries": ["US"] } }),
            json!({ "id": "b", "fields": { "offer": "Contract tracking", "titles": [" CFO", "Head of Ops"], "countries": ["US", "UK"] } }),
        ];
        assert_eq!(
            merged(&rows),
            json!({ "offer": "Contract tracking", "titles": ["COO", "CFO", "Head of Ops"], "industries": ["Legal"], "countries": ["US", "UK"] })
        );
        let doc = json!({ "accounts": [{ "id": "x", "stage": "aware", "industry": "Legal" }, { "id": "y", "stage": "aware", "industry": "Software" }] });
        assert_eq!(
            campaign_accounts(&doc, &json!({ "stage": "aware", "industry": "Legal" })).len(),
            1
        );
        assert_eq!(
            campaign_accounts(&doc, &json!({ "accountId": "y" }))[0]["id"],
            "y"
        );
        assert_eq!(host(" HTTPS://www.Acme.com:443/x?y"), "acme.com");
        assert_eq!(host("acme.io"), "acme.io");
    }
}
