//! Typed waterfall provider catalog and deterministic provider mock.
use crate::{OpResult, Result, text};
use serde_json::{Value, json};
use std::sync::LazyLock;
pub static TYPES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("waterfall_types.json")).expect("checked-in catalog")
});
fn hash(s: &str) -> u32 {
    s.chars().fold(2166136261u32, |a, c| {
        (a ^ u32::from(c.encode_utf16(&mut [0; 2])[0])).wrapping_mul(16777619)
    })
}
fn slug(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}
pub fn mock_find(i: &Value) -> Result<OpResult> {
    let t = text(&i["type"]);
    let provider = text(&i["provider"]);
    let prov = TYPES[&t]["providers"]
        .as_array()
        .and_then(|a| a.iter().find(|p| p["key"] == provider));
    let x = hash(&format!(
        "{t}|{provider}|{}|{}|{}|{}|{}",
        text(&i["linkedin_url"]),
        text(&i["email"]),
        text(&i["full_name"]),
        text(&i["company"]),
        text(&i["domain"])
    ));
    let rate = (prov.and_then(|p| p["rate"].as_f64()).unwrap_or(0.3) * 1.6).min(0.8);
    let cost = prov.and_then(|p| p["usd"].as_f64()).unwrap_or(0.);
    if f64::from(x % 1000) / 1000. >= rate {
        return Ok(OpResult::new(
            "miss",
            None,
            if prov.is_some_and(|p| p["bills_miss"] == true) {
                cost
            } else {
                0.
            },
            &provider,
        ));
    }
    let name = text(&i["full_name"]);
    let parts = name.split_whitespace().collect::<Vec<_>>();
    let f = slug(parts.first().copied().unwrap_or(""));
    let f = if f.is_empty() { "alex" } else { &f };
    let l = slug(&parts.iter().skip(1).copied().collect::<Vec<_>>().join(" "));
    let l = if l.is_empty() { "morgan" } else { &l };
    let company = text(&i["company"]);
    let domain = text(&i["domain"]);
    let co = if !company.trim().is_empty() {
        company.trim()
    } else if !domain.is_empty() {
        domain.split('.').next().unwrap_or("Acme")
    } else {
        "Acme"
    };
    let d = match t.as_str() {
        "phone" => {
            json!({"phone":format!("+1 {} 555 {:04}",["415","212","312","617","646"][x as usize%5],100+x%900),"line_type":if x.is_multiple_of(4){"landline"}else{"mobile"}})
        }
        "personal_email" => {
            json!({"email":format!("{f}.{l}@{}",["gmail.com","outlook.com","icloud.com"][x as usize%3])})
        }
        "linkedin" => {
            json!({"linkedin_url":format!("https://www.linkedin.com/in/{f}-{l}-{}",x%900+100)})
        }
        "domain" => json!({"domain":format!("{}.com",slug(co)),"name":co}),
        "company" => {
            json!({"name":regex::Regex::new(r"\b\w").expect("constant regex").replace_all(co,|m:&regex::Captures<'_>|m[0].to_uppercase()),"domain":i.get("domain").cloned().unwrap_or(json!(format!("{}.com",slug(co)))),"industry":(["Legal services","Accounting","Software","Staffing","Consulting","Engineering","Healthcare"][x as usize%7]),"employees":(10+x%490).to_string(),"founded":1990+x%33,"location":(["Austin, US","London, UK","Toronto, CA","Boston, US"][x as usize%4])})
        }
        _ => return Err(crate::bad(format!("Unknown waterfall type {t}"))),
    };
    Ok(OpResult::new("hit", Some(d), cost, &provider))
}
pub fn mock_check(i: &Value) -> OpResult {
    let phone = text(&i["phone"]);
    let x = hash(&format!("check|{phone}"));
    let check = text(&i["provider"]);
    OpResult::new(
        "hit",
        Some(
            json!({"valid":!x.is_multiple_of(10),"line_type":if phone.contains("landline")||x.is_multiple_of(5){"landline"}else{"mobile"}}),
        ),
        match check.as_str() {
            "tomba" => 0.0089,
            "trestleiq" => 0.015,
            _ => 0.,
        },
        &check,
    )
}
pub fn have(i: &Value) -> Vec<&'static str> {
    let mut ids = vec![];
    let li = text(&i["linkedin_url"]).to_lowercase();
    let co_li = text(&i["company_linkedin"]).to_lowercase();
    if li.contains("linkedin.com/in/") {
        ids.push("linkedin_url")
    }
    if li.contains("linkedin.com/company/")
        || li.contains("linkedin.com/school/")
        || co_li.contains("linkedin.com/company/")
        || co_li.contains("linkedin.com/school/")
    {
        ids.push("company_linkedin")
    }
    if text(&i["email"]).contains('@') {
        ids.push("email")
    }
    if !text(&i["domain"]).trim().is_empty() {
        ids.push("domain")
    }
    if text(&i["company"]).trim().len() >= 2 {
        ids.push("company")
    }
    if text(&i["full_name"]).trim().contains(' ') {
        if ids.contains(&"domain") {
            ids.push("name_domain")
        }
        if ids.contains(&"company") || ids.contains(&"domain") {
            ids.push("name_company")
        }
    }
    ids
}
