//! PR settings, one row per company (`pr_settings`), and the company profile requests and pitches are judged against
//! (Node `pipeline/pr/settings.ts`).

use super::util::{js_number, js_round, jstr, slice16, txt, uniq};
use super::{A, Pr, R, exec, one};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

pub fn defaults() -> Value {
    json!({
        "spokesperson": { "name": "", "title": "", "email": "", "bio": "" }, "topics": [], "dailyCap": 10, "minFit": 55,
        "sources": { "HARO": true, "Source of Sources": true, "Help a B2B Writer": true },
        "pitchCap": 20, "followUpDays": 4, "g2Url": "", "capterraUrl": "", "category": "",
    })
}
/// `{ ...a, ...b }` (b's keys win; a's order first).
pub fn spread(a: &Value, b: &Value) -> Value {
    let mut out: Map<String, Value> = a.as_object().cloned().unwrap_or_default();
    if let Some(o) = b.as_object() {
        for (k, v) in o {
            out.insert(k.clone(), v.clone());
        }
    }
    Value::Object(out)
}

pub async fn get_settings(pr: &Pr, company: &str) -> R<Value> {
    let doc = one(
        &pr.db,
        "select doc from pr_settings where company_id = $1",
        &[company.into()],
    )
    .await?
    .map(|r| r["doc"].clone())
    .unwrap_or(json!({}));
    let d = defaults();
    let mut s = spread(&d, &doc);
    s["spokesperson"] = spread(&d["spokesperson"], &doc["spokesperson"]);
    s["sources"] = spread(&d["sources"], &doc["sources"]);
    Ok(s)
}
/// A number setting (Node reads them as numbers).
pub fn num(s: &Value, k: &str) -> f64 {
    s[k].as_f64().unwrap_or_else(|| js_number(&s[k]))
}

fn line(v: &Value, n: usize) -> String {
    static NL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\r\n]+").expect("re"));
    slice16(NL.replace_all(&txt(v), " ").trim(), n)
}
fn or_cur<'a>(v: &'a Value, cur: &'a Value) -> &'a Value {
    if v.is_null() { cur } else { v }
}

/// Save what the screen sent, cleaned. Ok(saved) or Err(the error in plain words).
pub async fn save_settings(pr: &Pr, company: &str, patch: &Value) -> R<Result<Value, String>> {
    static EMAIL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^[^\s@<>]+@[^\s@<>]+\.[a-z]{2,}$").expect("re"));
    static G2: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^https://(www\.)?g2\.com/products/").expect("re"));
    static CAP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^https://(www\.)?capterra\.[a-z.]+/").expect("re"));
    let cur = get_settings(pr, company).await?;
    let mut next = cur.clone();
    let has = |k: &str| patch.get(k).is_some();
    if super::util::truthy(&patch["spokesperson"]) {
        let s = &patch["spokesperson"];
        let c = &cur["spokesperson"];
        next["spokesperson"] = json!({
            "name": line(or_cur(&s["name"], &c["name"]), 120),
            "title": line(or_cur(&s["title"], &c["title"]), 120),
            "email": line(or_cur(&s["email"], &c["email"]), 200).to_lowercase(),
            "bio": slice16(jstr(or_cur(&s["bio"], &c["bio"])).trim(), 600),
        });
        let e = txt(&next["spokesperson"]["email"]);
        if !e.is_empty() && !EMAIL.is_match(&e) {
            return Ok(Err("That email doesn't look right".into()));
        }
    }
    if let Some(t) = patch["topics"].as_array() {
        let ts: Vec<String> = t
            .iter()
            .map(|x| line(x, 60).to_lowercase())
            .filter(|x| !x.is_empty())
            .collect();
        next["topics"] = json!(uniq(ts));
    }
    // Any whole number: how many a day and how long to wait is the person's call.
    let pick = |k: &str, most: f64, msg: &str, next: &mut Value| -> Result<(), String> {
        let n = js_number(&patch[k]);
        if !(n.fract() == 0. && (1. ..=most).contains(&n)) {
            return Err(msg.into());
        }
        next[k] = json!(n as i64);
        Ok(())
    };
    if has("dailyCap")
        && let Err(e) = pick(
            "dailyCap",
            100_000.,
            "Type how many a day, 1 or more",
            &mut next,
        )
    {
        return Ok(Err(e));
    }
    if has("minFit") {
        let n = js_number(&patch["minFit"]);
        let n = if n.is_nan() || n == 0. {
            0.
        } else {
            js_round(n)
        };
        next["minFit"] = json!(n.clamp(0., 100.) as i64);
    }
    if has("pitchCap")
        && let Err(e) = pick(
            "pitchCap",
            100_000.,
            "Type how many a day, 1 or more",
            &mut next,
        )
    {
        return Ok(Err(e));
    }
    if has("followUpDays")
        && let Err(e) = pick(
            "followUpDays",
            365.,
            "Type how many working days, 1 to 365",
            &mut next,
        )
    {
        return Ok(Err(e));
    }
    for k in ["g2Url", "capterraUrl"] {
        if has(k) {
            let v = line(&patch[k], 300);
            let ok = if k == "g2Url" {
                G2.is_match(&v)
            } else {
                CAP.is_match(&v)
            };
            if !v.is_empty() && !ok {
                return Ok(Err(if k == "g2Url" {
                    "Use your G2 page, e.g. https://www.g2.com/products/…".into()
                } else {
                    "Use your Capterra page, e.g. https://www.capterra.com/p/…".into()
                }));
            }
            next[k] = json!(v);
        }
    }
    if has("category") {
        next["category"] = json!(line(&patch["category"], 80).to_lowercase());
    }
    if patch["sources"].is_object() || patch["sources"].is_array() {
        for k in super::digests::SOURCE_NAMES {
            if let Some(b) = patch["sources"].get(k).and_then(Value::as_bool) {
                next["sources"][k] = json!(b);
            }
        }
    }
    exec(
        &pr.db,
        "insert into pr_settings (company_id, doc, updated_at) values ($1, $2::jsonb, now()) on conflict (company_id) do update set doc = excluded.doc, updated_at = now()",
        &[company.into(), A::J(next.clone())],
    )
    .await?;
    Ok(Ok(next))
}

#[derive(Debug, Clone, Default)]
pub struct Spokesperson {
    pub name: String,
    pub title: String,
    pub email: String,
    pub bio: String,
}
#[derive(Debug, Clone)]
pub struct Proof {
    pub id: Value,
    pub fact: String,
    pub kind: String,
}
#[derive(Debug, Clone)]
pub struct Competitor {
    pub domain: String,
    pub name: String,
}
#[derive(Debug, Clone, Default)]
pub struct Profile {
    pub company: String,
    pub site: String,
    pub offerings: Vec<String>,
    pub buyers: String,
    pub seller_type: String,
    pub facts: Vec<String>,
    pub proof: Vec<Proof>,
    pub topics: Vec<String>,
    pub spokesperson: Spokesperson,
    pub competitors: Vec<Competitor>,
}

pub fn spokesperson_of(s: &Value) -> Spokesperson {
    let sp = &s["spokesperson"];
    Spokesperson {
        name: txt(&sp["name"]),
        title: txt(&sp["title"]),
        email: txt(&sp["email"]),
        bio: txt(&sp["bio"]),
    }
}
fn strs(v: &Value, n: usize) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().take(n).map(jstr).collect())
        .unwrap_or_default()
}

/// What we know about the company, for judging fit and for the prompts. Only facts the company gave us.
pub async fn profile_for(pr: &Pr, company: &str) -> R<Profile> {
    let s = get_settings(pr, company).await?;
    let doc = one(
        &pr.db,
        "select doc from company_state where company_id = $1 and key = 'search'",
        &[company.into()],
    )
    .await?
    .map(|r| r["doc"].clone())
    .unwrap_or(json!({}));
    let name = one(
        &pr.db,
        "select name from workspaces where id::text = $1",
        &[company.into()],
    )
    .await
    .ok()
    .flatten()
    .map(|r| txt(&r["name"]))
    .unwrap_or_default();
    // Set-up's copy fills what Search's doesn't have (a company onboarded through Company profile or the first run).
    let a = crate::b::profile::load_a(&pr.db, company).await;
    let ctx = crate::b::profile::fill(&doc["context"], &a.context());
    let c = &ctx;
    let mut doc = doc;
    if doc["competitors"].as_array().is_none_or(Vec::is_empty) {
        doc["competitors"] = Value::Array(a.competitors_b());
    }
    let mut topics: Vec<String> = s["topics"]
        .as_array()
        .into_iter()
        .flatten()
        .map(jstr)
        .collect();
    for t in doc["topics"].as_array().into_iter().flatten() {
        if t["on"] != false {
            topics.push(match t.get("name") {
                None => "undefined".into(),
                Some(n) => jstr(n).to_lowercase(),
            });
        }
    }
    if topics.is_empty() {
        topics = a.topics();
    }
    let company_name = [txt(&c["company"]), name]
        .into_iter()
        .find(|x| !x.is_empty())
        .unwrap_or_default();
    Ok(Profile {
        company: company_name,
        site: txt(&c["site"]),
        offerings: strs(&c["offerings"], 10),
        buyers: txt(&c["buyers"]),
        seller_type: txt(&c["sellerType"]),
        facts: strs(&c["productFacts"], 15),
        proof: doc["proof"]
            .as_array()
            .into_iter()
            .flatten()
            .take(20)
            .map(|p| Proof {
                id: p["id"].clone(),
                fact: txt(&p["fact"]),
                kind: txt(&p["type"]),
            })
            .collect(),
        topics: uniq(topics),
        spokesperson: spokesperson_of(&s),
        competitors: doc["competitors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|x| {
                x["on"] != false
                    && !super::util::truthy(&x["mine"])
                    && super::util::truthy(&x["domain"])
            })
            .take(15)
            .map(|x| {
                let d = jstr(&x["domain"]).to_lowercase();
                let d = d.strip_prefix("www.").map(str::to_owned).unwrap_or(d);
                Competitor {
                    name: d.split('.').next().unwrap_or("").to_owned(),
                    domain: d,
                }
            })
            .collect(),
    })
}
