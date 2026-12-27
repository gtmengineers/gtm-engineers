//! Immutable operation metadata; no dynamically growing operation cache.
use crate::{OpResult, Result, bad, text};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::LazyLock;
static OPS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("operations.json")).expect("checked-in operation catalog")
});
#[derive(Clone, Debug)]
pub struct Operation {
    pub id: String,
    pub label: String,
    pub ttl: f64,
    pub usd: f64,
    pub returns_list: bool,
    pub method: Option<String>,
    fields: Value,
}
impl Operation {
    /// The most one call with this input usually costs: people at a company are paid for by the person, with at least
    /// one search a title.
    pub fn usd_for(&self, input: &Value) -> f64 {
        if self.id != "people.at_company" {
            return self.usd;
        }
        let titles = input["titles"].as_array().map_or(0, Vec::len) as f64;
        self.usd * input["limit"].as_f64().unwrap_or(3.).max(titles)
    }
    /// The most a number field may be (a provider's own limit), if it has one.
    pub fn most(&self, field: &str) -> Option<f64> {
        self.fields[field]["max"].as_f64()
    }
}
pub fn get_operation(id: &str) -> Result<Operation> {
    if let Some(tool) = id.strip_prefix("tool.").and_then(crate::toolkit::get) {
        return Ok(Operation {
            id: id.into(),
            label: tool.name.clone(),
            ttl: 3.,
            usd: tool.est_usd.max(0.001),
            returns_list: true,
            method: None,
            fields: Value::Null,
        });
    }
    let o = OPS
        .iter()
        .find(|o| o["id"] == id)
        .ok_or_else(|| bad(format!("Unknown operation: {id}")))?;
    Ok(Operation {
        method: None,
        id: id.into(),
        label: text(&o["label"]),
        ttl: o["ttl"].as_f64().unwrap_or(0.),
        usd: o["usd"].as_f64().unwrap_or(0.),
        returns_list: o["returnsList"] == true,
        fields: o["fields"].clone(),
    })
}
pub fn lookup_operation(endpoint: &str, method: Option<&str>) -> Operation {
    Operation {
        method: method.map(str::to_owned),
        id: format!("lookup:{endpoint}"),
        label: crate::lookups::LOOKUPS
            .iter()
            .find(|l| l["endpoint"] == endpoint)
            .map_or("Lookup".into(), |l| text(&l["name"])),
        ttl: 7.,
        usd: crate::lookups::lookup_estimate(endpoint),
        returns_list: false,
        fields: Value::Null,
    }
}
impl Operation {
    pub fn validate(&self, input: &Value) -> std::result::Result<Value, String> {
        if !input.is_object() {
            return Err("Missing or bad input: input".into());
        }
        if self.fields.is_null() {
            return Ok(input.clone());
        }
        let mut out = serde_json::Map::new();
        let mut errors = vec![];
        if let Some(fields) = self.fields.as_object() {
            for (k, f) in fields {
                match input.get(k) {
                    None if f["optional"] == true => (),
                    Some(v) if v.is_null() && f["nullable"] == true => {
                        out.insert(k.clone(), v.clone());
                    }
                    Some(v)
                        if match f["type"].as_str().unwrap_or("") {
                            "string" | "enum" => v.is_string(),
                            "number" => v.is_number(),
                            "boolean" => v.is_boolean(),
                            "array" => v.as_array().is_some_and(|a| a.iter().all(Value::is_string)),
                            _ => true,
                        } =>
                    {
                        out.insert(k.clone(), v.clone());
                    }
                    _ => errors.push(k.clone()),
                }
            }
        }
        if let Some(fields) = self.fields.as_object() {
            for (k, f) in fields {
                if let Some(v) = out.get(k) {
                    let length = v
                        .as_str()
                        .map(|s| s.encode_utf16().count() as f64)
                        .or_else(|| v.as_array().map(|a| a.len() as f64))
                        .or_else(|| v.as_f64());
                    let invalid = length.is_some_and(|n| {
                        f["min"].as_f64().is_some_and(|m| n < m)
                            || f["max"].as_f64().is_some_and(|m| n > m)
                    }) || f["int"] == true
                        && v.as_f64().is_some_and(|n| n.fract() != 0.)
                        || f["enum"].as_array().is_some_and(|a| {
                            if let Some(vals) = v.as_array() {
                                vals.iter().any(|v| !a.contains(v))
                            } else {
                                !a.contains(v)
                            }
                        });
                    if invalid && !errors.contains(k) {
                        errors.push(k.clone())
                    }
                }
            }
        }
        if self.id == "email.find"
            && !input["domain"].as_str().is_some_and(|s| !s.is_empty())
            && !input["linkedin_url"]
                .as_str()
                .is_some_and(|s| s.to_lowercase().contains("linkedin.com/in/"))
        {
            errors.push("domain".into())
        }
        if errors.is_empty() {
            Ok(Value::Object(out))
        } else {
            Err(format!("Missing or bad input: {}", errors.join(", ")))
        }
    }
    pub fn display(&self, d: &Value) -> String {
        if let Some(id) = self.id.strip_prefix("tool.") {
            return d.as_array().map_or_else(
                || {
                    d.get("display")
                        .or_else(|| d.get("summary"))
                        .map_or("Done".into(), text)
                },
                |a| {
                    format!(
                        "{} {}",
                        a.len(),
                        crate::toolkit::things::noun(crate::toolkit::things::kind_of(id), a.len())
                    )
                },
            );
        }
        match self.id.as_str() {
            "email.find" | "email.find.via" | "email.pattern" | "email.guess" => {
                d["email"].as_str().unwrap_or("Not found").into()
            }
            "email.verify" | "email.verify.via" => d["status"].as_str().unwrap_or("Unknown").into(),
            "hiring.signals" => format!("{} · {}", text(&d["title"]), text(&d["posted"])),
            "decision_maker" => format!("{} · {}", text(&d["name"]), text(&d["title"])),
            "signal.funding" => format!(
                "{}{} · {}",
                text(&d["round"]),
                d.get("amount")
                    .filter(|v| crate::template::is_truthy(v))
                    .map_or(String::new(), |v| format!(" · {}", text(v))),
                text(&d["date"])
            ),
            "signal.news" => format!("{} · {}", text(&d["title"]), text(&d["date"])),
            "wf.find" => ["phone", "email", "linkedin_url", "domain", "name"]
                .iter()
                .find_map(|k| d.get(k).filter(|v| !v.is_null()))
                .map_or("Found".into(), text),
            "wf.check" => format!(
                "{}{}",
                if d["valid"] == true {
                    "valid"
                } else {
                    "invalid"
                },
                d["line_type"]
                    .as_str()
                    .map_or(String::new(), |s| format!(" · {s}"))
            ),
            "people.at_company" => {
                let n = d.as_array().map_or(0, Vec::len);
                format!("{n} {}", if n == 1 { "person" } else { "people" })
            }
            "people.find" | "companies.find" => format!(
                "{} {}",
                d["rows"]
                    .as_array()
                    .map(|a| a.len() as u64)
                    .or_else(|| d["count"].as_u64())
                    .unwrap_or(0),
                if self.id == "people.find" {
                    "people"
                } else {
                    "companies"
                }
            ),
            "web.list" => format!("{} listed", d["items"].as_array().map_or(0, Vec::len)),
            "maps.search" | "companies.hiring" | "crm.list" | "social.posts"
            | "social.engagers" | "instagram.search" | "meta_ads.search" => format!(
                "{} {}",
                d.as_array().map_or(0, Vec::len),
                match self.id.as_str() {
                    "maps.search" => "places",
                    "companies.hiring" => "companies",
                    "crm.list" => "contacts",
                    "social.posts" => "posts",
                    "social.engagers" => "people",
                    "instagram.search" => "accounts",
                    _ => "rows",
                }
            ),
            "person.profile" => d["headline"]
                .as_str()
                .or(d["full_name"].as_str())
                .unwrap_or("Found")
                .into(),
            "companies.similar" => format!("{} companies", text(&d["count"])),
            "company.headcount" => format!(
                "{} employees{}",
                grouped(d["employees"].as_f64().unwrap_or(0.)),
                d["growth_6m"].as_f64().map_or(String::new(), |n| format!(
                    " · {}{n}% in 6 months",
                    if n > 0. { "+" } else { "" }
                ))
            ),
            "domain.traffic" => format!(
                "{} clicks/mo{}",
                grouped(d["organic_clicks"].as_f64().unwrap_or(0.)),
                d["ad_budget"]
                    .as_f64()
                    .filter(|n| *n != 0.)
                    .map_or(String::new(), |n| format!(" · ${} ads/mo", grouped(n)))
            ),
            "web.scrape" => d["title"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or(d["text"].as_str())
                .unwrap_or("Empty page")
                .chars()
                .take(100)
                .collect(),
            "domain.emails" => format!(
                "{} emails{}",
                text(&d["count"]),
                d["pattern"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map_or(String::new(), |s| format!(" · {s}"))
            ),
            "company.jobs" => format!("{} open roles · {}", text(&d["count"]), text(&d["latest"])),
            "social.latest" => d["latest"]
                .as_str()
                .unwrap_or("No posts")
                .chars()
                .take(120)
                .collect(),
            "signal.job_change" => {
                if d["changed"] == true {
                    format!("Now {} at {}", text(&d["title"]), text(&d["new_company"]))
                } else {
                    "Same job".into()
                }
            }
            "web.people" => format!(
                "{}{}",
                text(&d["name"]),
                d["title"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map_or(String::new(), |s| format!(" · {s}"))
            ),
            "tech.stack" => d.as_array().map_or("No result".into(), |a| {
                a.iter().take(4).map(text).collect::<Vec<_>>().join(", ")
            }),
            "company.search" => format!("{} companies", d.as_array().map_or(0, Vec::len)),
            "company.details" => {
                let parts: Vec<String> = ["industry", "employee_range", "country"]
                    .iter()
                    .map(|k| text(&d[*k]))
                    .filter(|s| !s.is_empty())
                    .collect();
                if parts.is_empty() {
                    text(&d["company"])
                } else {
                    parts.join(" · ")
                }
            }
            "signal.ads" | "signal.traffic" | "signal.words" | "signal.sec"
            | "signal.complaints" => crate::signals::display(&self.id, d),
            _ => {
                if let Some(a) = d.as_array() {
                    format!("{} results", a.len())
                } else {
                    d.to_string().chars().take(120).collect()
                }
            }
        }
    }
}
pub fn h(s: &str) -> u32 {
    let b = Sha256::digest(s.as_bytes());
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}
fn hit(d: Value, cost: f64, p: &str) -> OpResult {
    OpResult::new("hit", Some(d), cost, p)
}
fn miss(cost: f64, p: &str) -> OpResult {
    OpResult::new("miss", None, cost, p)
}
const FIRST: [&str; 12] = [
    "Paige", "Marcus", "Dana", "Hannah", "Ivy", "Leo", "Sam", "Ana", "Noah", "Maya", "Ryan",
    "Elena",
];
const LAST: [&str; 10] = ["S.", "T.", "K.", "L.", "M.", "P.", "R.", "D.", "B.", "C."];
pub fn mock_operation(
    op: &Operation,
    i: &Value,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<OpResult> {
    let domain = text(&i["domain"]);
    let name = text(&i["full_name"]);
    let email = text(&i["email"]);
    if op.id.starts_with("lookup:") {
        let endpoint = op.id.trim_start_matches("lookup:");
        let x = h(&format!("{endpoint}{i}"));
        return Ok(if x.is_multiple_of(5) {
            miss(op.usd, "mock-lookup")
        } else {
            let first = i
                .as_object()
                .and_then(|o| o.values().next())
                .map_or("it".into(), text);
            hit(
                json!({"value":format!("Sample {} for {first}",op.label.to_lowercase()),"score":x%100,"items":[{"name":format!("Result {}",x%7),"url":format!("https://example.com/{}",x%97)}]}),
                op.usd,
                "mock-lookup",
            )
        });
    }
    if [
        "signal.words",
        "signal.sec",
        "signal.complaints",
        "signal.ads",
        "signal.traffic",
    ]
    .contains(&op.id.as_str())
    {
        return crate::signals::mock_signal(&op.id, i, now);
    }
    Ok(match op.id.as_str() {
        "email.find" | "email.find.via" => {
            let domain = if domain.is_empty() {
                mock_domain(
                    i["linkedin_url"]
                        .as_str()
                        .unwrap_or("")
                        .split("/in/")
                        .nth(1)
                        .unwrap_or("")
                        .split('/')
                        .next()
                        .unwrap_or(""),
                )
            } else {
                domain
            };
            let via = op.id.ends_with(".via");
            let provider = text(&i["provider"]);
            let x = h(&if via {
                format!("via{provider}{domain}{name}")
            } else {
                format!("email{domain}{name}")
            });
            if if via {
                x % 100 >= 35
            } else {
                x.is_multiple_of(7)
            } {
                miss(0., if via { &provider } else { "mock-email" })
            } else {
                let first = name.split(' ').next().unwrap_or("contact").to_lowercase();
                hit(
                    json!({"email":format!("{first}@{domain}")}),
                    if via { 0.005 } else { 0.03 },
                    if via {
                        &provider
                    } else if x % 2 == 1 {
                        "mock-email-a"
                    } else {
                        "mock-email-b"
                    },
                )
            }
        }
        "email.pattern" => {
            let x = h(&format!("pattern{domain}{name}"));
            let parts = name.split(' ').collect::<Vec<_>>();
            let f = parts.first().copied().unwrap_or("").to_lowercase();
            let l = parts
                .last()
                .copied()
                .unwrap_or("")
                .to_lowercase()
                .chars()
                .filter(char::is_ascii_lowercase)
                .collect::<String>();
            if x.is_multiple_of(5) || f.is_empty() || l.is_empty() || parts.len() < 2 {
                miss(0.01, "mock-pattern")
            } else {
                hit(
                    json!({"email":format!("{f}.{l}@{domain}"),"pattern":true}),
                    0.01,
                    "mock-pattern",
                )
            }
        }
        "email.verify" | "email.verify.via" => {
            let filtrat = i["provider"] == "filtrat";
            let x = h(&format!(
                "{}{email}",
                if filtrat { "catchall" } else { "verify" }
            ));
            let status = if if filtrat {
                x % 5 >= 3
            } else {
                x.is_multiple_of(11)
            } {
                "catch_all"
            } else {
                "valid"
            };
            hit(
                json!({"email":email,"status":status}),
                if filtrat { 0.00125 } else { 0.005 },
                if op.id.ends_with(".via") {
                    i["provider"].as_str().unwrap_or("")
                } else {
                    "mock-verify"
                },
            )
        }
        "hiring.signals" => {
            let x = h(&format!("hire{domain}"));
            let beauty = [
                "skin",
                "beauty",
                "botanical",
                "naturals",
                "apothecary",
                "cosmetic",
            ]
            .iter()
            .any(|s| domain.to_lowercase().contains(s));
            let roles = if beauty {
                [
                    "Growth Lead",
                    "Performance Marketing Manager",
                    "Paid Social Lead",
                    "Growth Marketer",
                    "Creative Strategist",
                ]
            } else {
                [
                    "Head of Operations",
                    "Operations Manager",
                    "Legal Operations Lead",
                    "Contract Manager",
                    "Finance Operations Lead",
                ]
            };
            if x % 10 < 4 {
                miss(0., "mock-jobs")
            } else {
                hit(
                    json!({"title":roles[x as usize%5],"posted":format!("2026-10-{:02}",1+x%27),"source":"careers page"}),
                    0.02,
                    "mock-jobs",
                )
            }
        }
        "decision_maker" => {
            let x = h(&format!("dm{domain}"));
            let f = FIRST[x as usize % 12];
            let titles = i["titles"].as_array().filter(|a| !a.is_empty());
            let title = titles.map_or("Head of Growth".into(), |a| text(&a[x as usize % a.len()]));
            if x.is_multiple_of(12) {
                miss(0.02, "mock-people")
            } else {
                hit(
                    json!({"name":format!("{f} {}",LAST[(x>>4)as usize%10]),"first_name":f,"title":gtm_core::job_title::job_title(&title)}),
                    0.02,
                    "mock-people",
                )
            }
        }
        "signal.funding" => {
            let x = h(&format!("fund{domain}"));
            if !x.is_multiple_of(3) {
                miss(0.01, "mock-funding")
            } else {
                hit(
                    json!({"round":(["Seed","Series A","Series B"][x as usize%3]),"amount":format!("${}M",3+x%20),"date":format!("2026-{:02}-{:02}",8+x%3,1+x%27)}),
                    0.01,
                    "mock-funding",
                )
            }
        }
        "signal.news" => {
            let x = h(&format!("news{domain}"));
            if x % 2 == 1 {
                miss(0.04, "mock-news")
            } else {
                let n = domain.split('.').next().unwrap_or("");
                let n = capitalise(n);
                hit(
                    json!({"title":format!("{n} {}",["opens first retail pop-up","launches in the UK","hires a new CMO","partners with Sephora","recalls a product batch"][x as usize%5]),"date":format!("2026-10-{:02}",1+x%28),"url":format!("https://news.example/{}",domain.split('.').next().unwrap_or(""))}),
                    0.04,
                    "mock-news",
                )
            }
        }
        "company.search" => mock_company_search(i),
        "company.details" => mock_company_details(i),
        _ => return crate::mock::operation(op, i, now),
    })
}
/// The app's mock for `company.details`: a made-up company from its domain or name.
fn mock_company_details(i: &Value) -> OpResult {
    let key = if i["domain"].is_string() {
        text(&i["domain"])
    } else {
        text(&i["name"])
    };
    let k: u32 = key.encode_utf16().map(u32::from).sum();
    let lo = [11, 51, 201, 501][k as usize % 4];
    let company = if i["name"].is_string() {
        text(&i["name"])
    } else {
        key.split('.').next().unwrap_or("").to_owned()
    };
    let domain = if i["domain"].is_string() {
        text(&i["domain"])
    } else {
        let n: String = text(&i["name"])
            .to_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .collect();
        format!("{n}.com")
    };
    hit(
        json!({ "company": company, "domain": domain, "description": "Makes software for growing teams.", "industry": "Software Development",
            "employees": lo, "employee_range": format!("{lo} to {}", lo * 4 - 1), "country": "United States", "location": "Austin, United States" }),
        0.0009,
        "mock",
    )
}
fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |first| {
        format!("{}{}", first.to_uppercase(), c.as_str())
    })
}
fn mock_domain(slug: &str) -> String {
    let cos = [
        "Northwind Freight",
        "Kestrel Dental",
        "Halcyon Labs",
        "Ridgeway Partners",
        "Brightpath Energy",
        "Orbit Clinics",
        "Clearwave Group",
        "Stonepath Legal",
        "Openfield Health",
        "Swiftline Systems",
        "Marlow Health",
        "Ironbridge Capital",
    ];
    format!(
        "{}.com",
        cos[h(&format!("co{slug}")) as usize % cos.len()]
            .to_lowercase()
            .chars()
            .filter(char::is_ascii_lowercase)
            .collect::<String>()
    )
}
fn mock_company_search(i: &Value) -> OpResult {
    let n = i["limit"].as_u64().unwrap_or(25).min(100) as usize;
    let seed = json!([
        i["keywords"],
        i["countries"],
        i["employees_min"],
        i["employees_max"]
    ])
    .to_string();
    let lo = i["employees_min"].as_u64().unwrap_or(10);
    let hi = i["employees_max"].as_u64().unwrap_or(500);
    let off = i["offset"].as_u64().unwrap_or(0);
    let beauty = ["skin", "beauty", "cosmetic", "dtc", "apparel"]
        .iter()
        .any(|s| i["keywords"].to_string().to_lowercase().contains(s));
    let a = [
        "Glow", "Salt", "Vela", "Copper", "Pebble", "Tide", "Meadow", "Fern", "Ridge", "Halo",
        "Lumen", "Juniper", "Clover", "Ember", "Willow", "Nova",
    ];
    let b = if beauty {
        [
            "Skin",
            "Botanicals",
            "Beauty",
            "Labs",
            "and Co",
            "Goods",
            "Studio",
            "Naturals",
            "House",
            "Apothecary",
        ]
    } else {
        [
            "Labs",
            "Systems",
            "Group",
            "Partners",
            "Software",
            "Logistics",
            "Health",
            "Capital",
            "Works",
            "Studio",
        ]
    };
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for j in 0..n * 4 {
        if out.len() >= n {
            break;
        }
        let x = h(&format!("{seed}{}", j as u64 + off * 4));
        let name = format!("{} {}", a[x as usize % 16], b[(x >> 5) as usize % 10]);
        let domain = format!(
            "{}.com",
            name.to_lowercase()
                .replace("and co", "andco")
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .collect::<String>()
        );
        if !seen.insert(domain.clone()) {
            continue;
        }
        let emp = if (x >> 9).is_multiple_of(10) {
            3.max(lo / 2)
        } else {
            lo + u64::from(x >> 3) % hi.saturating_sub(lo).max(1)
        };
        out.push(json!({"company":name,"domain":domain,"employees":emp,"country":i["countries"].as_array().and_then(|a|a.first()).cloned().unwrap_or(json!("United States")),"is_agency":(x>>13).is_multiple_of(9)}));
    }
    hit(json!(out), 0., "mock-search")
}

fn grouped(n: f64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    let whole = s.split('.').next().unwrap_or("");
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',')
        }
        out.push(c)
    }
    if let Some((_, f)) = s.split_once('.') {
        out.push('.');
        out.push_str(f)
    }
    out
}
