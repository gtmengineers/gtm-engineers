//! One-company (1:1) LinkedIn campaigns under LinkedIn's 300-member minimum (Node `abm-flow/lookalikes.ts`):
//! real companies like the account join the campaign's company list until LinkedIn counts 300+: same industry, half to
//! twice its size, in the countries of the campaign's ICPs, never a data, list, research, agency or staffing
//! company, never one already on the list or in another campaign. The screen shows only the account.
use crate::toolkit::js;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashSet;

/// Kinds of company never used to pad an audience (they'd see ads meant for buyers).
pub const NOT_PADDING: &[&str] = &[
    "data",
    "information services",
    "market research",
    "list",
    "lead generation",
    "marketing services",
    "advertising",
    "agency",
    "agencies",
    "staffing",
    "recruiting",
    "consulting",
    "outsourcing",
];

/// `host`: "https://www.Acme.com/x?y" → "acme.com".
pub fn host(v: &Value) -> String {
    let s = if v.is_null() {
        String::new()
    } else {
        js::string(v)
    };
    let s = js::trim(&s).to_lowercase();
    let s = match s.find("://") {
        Some(i) if i > 0 && s[..i].chars().all(|c| c.is_ascii_lowercase()) => s[i + 3..].to_owned(),
        _ => s,
    };
    let s = s.strip_prefix("www.").unwrap_or(&s);
    s.split(['/', '?', '#', ':'])
        .next()
        .unwrap_or("")
        .to_owned()
}

fn list<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> {
    v[k].as_array().into_iter().flatten()
}

/// The search for companies like the account (None when the campaign has no account): the filters, and the domains
/// that are taken.
pub fn lookalike_filters(
    doc: &Value,
    c: &Value,
    countries: &[String],
) -> Option<(Value, HashSet<String>)> {
    let a = list(doc, "accounts").find(|x| x["id"] == c["accountId"])?;
    let mut taken: Vec<String> = vec![];
    for d in list(doc, "accounts")
        .map(|x| host(&x["domain"]))
        .chain(
            list(doc, "campaigns").flat_map(|x| list(x, "lookalikes").map(|l| host(&l["domain"]))),
        )
        .chain(list(doc, "candidates").map(|x| host(&x["domain"])))
    {
        if !d.is_empty() && !taken.contains(&d) {
            taken.push(d);
        }
    }
    let e = a["employees"]
        .as_f64()
        .filter(|e| *e != 0. && e.is_finite())
        .unwrap_or(50.);
    let emp = e.max(1.);
    let mut f = json!({ "kind": "companies", "size_min": ((emp / 2.).round()).max(1.) as i64, "size_max": (emp * 2.).round() as i64,
        "not_industries": NOT_PADDING, "exclude_list": taken });
    if js::truthy(&a["industry"]) {
        f["industries"] = json!([a["industry"]]);
    }
    if !countries.is_empty() {
        f["locations"] = json!(countries);
    }
    Some((f, taken.into_iter().collect()))
}

/// The search's rows as lookalikes, best fit first: named, with a domain not taken, never a padding kind.
pub fn lookalikes_of(rows: &[Value], account: &Value, taken: &HashSet<String>) -> Vec<Value> {
    let bad = |x: &Value| {
        let s = |k: &str| {
            if x[k].is_null() {
                String::new()
            } else {
                js::string(&x[k])
            }
        };
        let t = format!("{} {} {}", s("industry"), s("name"), s("description")).to_lowercase();
        NOT_PADDING.iter().any(|w| t.contains(w))
    };
    rows.iter()
        .filter(|x| js::truthy(&x["name"]) && !host(&x["domain"]).is_empty() && !taken.contains(&host(&x["domain"])) && !bad(x))
        .enumerate()
        .map(|(i, x)| {
            let industry = if !x["industry"].is_null() { &x["industry"] } else { &account["industry"] };
            let employees = js::to_number(&x["employees"]);
            json!({ "name": js::slice(&js::string(&x["name"]), 120), "domain": host(&x["domain"]),
                    "industry": if industry.is_null() { String::new() } else { js::string(industry) },
                    "employees": if employees.is_finite() && employees != 0. { js::jnum(employees) } else { json!(0) },
                    "fit": js::jnum(1. - i as f64 / 100.) })
        })
        .collect()
}

/// Up to `n` companies like the campaign's account, best fit first. One company search (at cost, cents).
pub async fn find_lookalikes(
    db: &PgPool,
    data: Option<&gtm_providers::Providers>,
    company: &str,
    doc: &Value,
    c: &Value,
    countries: &[String],
    n: usize,
) -> Vec<Value> {
    let Some((f, taken)) = lookalike_filters(doc, c, countries) else {
        return vec![];
    };
    let account = list(doc, "accounts")
        .find(|x| x["id"] == c["accountId"])
        .cloned()
        .unwrap_or(Value::Null);
    let r = crate::outbound::search::preview_rows(db, data, company, &f, n)
        .await
        .unwrap_or(Value::Null);
    let rows = r["rows"].as_array().cloned().unwrap_or_default();
    lookalikes_of(&rows, &account, &taken)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_is_the_accounts_kind_in_the_icp_countries() {
        let doc = json!({
            "accounts": [{ "id": "a1", "name": "Acme", "domain": "https://www.Acme.com/", "industry": "Legal services", "employees": 120 }],
            "campaigns": [{ "id": "c0", "lookalikes": [{ "domain": "taken.io" }] }],
            "candidates": [{ "domain": "cand.co" }],
        });
        let c = json!({ "id": "c1", "accountId": "a1" });
        let (f, taken) = lookalike_filters(&doc, &c, &["United States".into(), "Canada".into()])
            .expect("filters");
        assert_eq!(f["size_min"], 60);
        assert_eq!(f["size_max"], 240);
        assert_eq!(f["industries"], json!(["Legal services"]));
        assert_eq!(f["locations"], json!(["United States", "Canada"]));
        assert_eq!(
            f["exclude_list"],
            json!(["acme.com", "taken.io", "cand.co"])
        );
        assert!(taken.contains("cand.co"));
        // No ICP countries: anywhere.
        let (f, _) = lookalike_filters(&doc, &c, &[]).expect("filters");
        assert!(f.get("locations").is_none());
        assert!(lookalike_filters(&doc, &json!({ "id": "c2" }), &[]).is_none());

        let rows = vec![
            json!({ "name": "Lexo", "domain": "lexo.com", "industry": "Legal services", "employees": "90" }),
            json!({ "name": "Data Co", "domain": "dataco.com", "industry": "Information Services" }),
            json!({ "name": "Taken", "domain": "www.taken.io" }),
            json!({ "name": "", "domain": "noname.com" }),
            json!({ "name": "Brief", "domain": "brief.law" }),
        ];
        let out = lookalikes_of(&rows, &doc["accounts"][0], &taken);
        assert_eq!(
            out,
            vec![
                json!({ "name": "Lexo", "domain": "lexo.com", "industry": "Legal services", "employees": 90, "fit": 1 }),
                json!({ "name": "Brief", "domain": "brief.law", "industry": "Legal services", "employees": 0, "fit": 0.99 }),
            ]
        );
    }
}
