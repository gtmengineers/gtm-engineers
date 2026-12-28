//! One company profile for every agent. Set-up's company records (`frame.COMPANY`, `frame.ICPS`, `frame.COMPETITORS`,
//! `frame.BRAND`) and Search's workspace (`company_state` "search": context, competitors, topics) hold the same facts.
//! A confirmed site read writes both, and readers of Search's copy fall back to set-up's, so a company is never asked
//! again for what it already said.
use super::search_act::{self as engine, Crash};
use super::site_first::{FIELDS, clean_facts, domain_of};
use super::{R, records};
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use std::collections::HashSet;
use std::sync::LazyLock;

/// Set-up's copy of the profile.
#[derive(Debug, Clone, Default)]
pub struct A {
    /// `frame.COMPANY` (an object; Null when never saved).
    pub company: Value,
    pub icps: Vec<Value>,
    pub competitors: Vec<Value>,
    pub products: Vec<Value>,
    pub brand: Value,
    pub ws_name: String,
    pub ws_domain: String,
}

fn s(v: &Value) -> String {
    v.as_str()
        .map(|x| js::trim(x).to_owned())
        .unwrap_or_default()
}
fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(s)
        .filter(|x| !x.is_empty())
        .collect()
}
fn empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(x) => x.trim().is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        _ => false,
    }
}

/// Set-up's copy for a company. Reads never fail a caller: anything unreadable is empty.
pub async fn load_a(db: &PgPool, company: &str) -> A {
    try_load_a(db, company).await.unwrap_or_default()
}
async fn try_load_a(db: &PgPool, company: &str) -> Result<A, sqlx::Error> {
    let rows = sqlx::query(
        "select kind, key, doc from wh.records where company_id::text = $1
           and kind = any(array['frame.COMPANY','frame.ICPS','frame.COMPETITORS','frame.PRODUCTS','frame.BRAND'])
         order by kind, sort, key",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    let mut a = A::default();
    for r in rows {
        let (kind, key, doc): (String, String, Value) = (r.get("kind"), r.get("key"), r.get("doc"));
        let v = doc["value"].clone();
        match (kind.as_str(), key == "=") {
            ("frame.COMPANY", true) => a.company = v,
            ("frame.BRAND", true) => a.brand = v,
            ("frame.ICPS", false) => a.icps.push(v),
            ("frame.COMPETITORS", false) => a.competitors.push(v),
            ("frame.PRODUCTS", false) => a.products.push(v),
            _ => {}
        }
    }
    let w = sqlx::query("select name, domain from workspaces where id::text = $1")
        .bind(company)
        .fetch_optional(db)
        .await?;
    if let Some(w) = w {
        a.ws_name = w.get::<Option<String>, _>("name").unwrap_or_default();
        a.ws_domain = w.get::<Option<String>, _>("domain").unwrap_or_default();
    }
    Ok(a)
}

/// "CFO, Controller at SaaS companies with 50-500 employees" for one buyer group.
pub fn describe(b: &Value) -> String {
    let titles = match &b["titles"] {
        Value::String(t) => js::trim(t).to_owned(),
        t => strings(t).join(", "),
    };
    let mut out = if titles.is_empty() {
        s(&b["name"])
    } else {
        titles
    };
    let industry = s(&b["industry"]);
    if !industry.is_empty() {
        out = format!("{out} at {industry} companies");
    }
    let size = s(&b["size"]);
    if !size.is_empty() {
        out = format!("{out} with {size}");
    }
    out
}

impl A {
    pub fn name(&self) -> String {
        let n = s(&self.company["name"]);
        if n.is_empty() {
            self.ws_name.clone()
        } else {
            n
        }
    }
    pub fn site(&self) -> String {
        domain_of(&self.company["site"])
            .or_else(|| domain_of(&json!(self.ws_domain)))
            .unwrap_or_default()
    }
    /// Buyer groups: the confirmed ones, else set-up's ICP cards.
    pub fn buyers(&self) -> Vec<Value> {
        let b = self.company["buyers"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if b.is_empty() { self.icps.clone() } else { b }
    }
    pub fn buyers_text(&self) -> String {
        // "Who you sell to" as the person wrote it in Company brain wins over the groups the site read found.
        let own = s(&self.company["audience"]);
        if !own.is_empty() {
            return own;
        }
        self.buyers()
            .iter()
            .map(describe)
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join("; ")
    }
    /// Anything the company told us beyond its name.
    pub fn has_facts(&self) -> bool {
        !s(&self.company["pitch"]).is_empty()
            || !self.buyers().is_empty()
            || !self.products.is_empty()
    }
    /// One product in words: its name, or its one line when the name is just the company's (the product the site read
    /// saves is named after the company, with what it sells as the line).
    pub fn offer_of(&self, p: &Value) -> String {
        let (name, line) = (s(&p["name"]), s(&p["line"]));
        if !line.is_empty() && (name.is_empty() || name.eq_ignore_ascii_case(&self.name())) {
            line
        } else {
            name
        }
    }
    /// What they sell: the products, else the pitch.
    pub fn offerings(&self) -> Vec<String> {
        let p: Vec<String> = self
            .products
            .iter()
            .map(|p| self.offer_of(p))
            .filter(|x| !x.is_empty())
            .collect();
        if !p.is_empty() {
            return p;
        }
        let pitch = s(&self.company["pitch"]);
        if pitch.is_empty() {
            vec![]
        } else {
            vec![pitch]
        }
    }
    /// Search's context shape, from set-up's copy (null when set-up holds nothing but a name).
    pub fn context(&self) -> Value {
        if !self.has_facts() {
            return Value::Null;
        }
        let voice = [s(&self.brand["voice"]), s(&self.company["tone"])]
            .into_iter()
            .find(|x| !x.is_empty())
            .unwrap_or_default();
        let mut c = json!({
            "site": self.site(), "company": self.name(), "pitch": s(&self.company["pitch"]),
            "offerings": self.offerings(), "buyers": self.buyers_text(), "sellerType": "product",
            "voice": voice, "productFacts": strings(&self.company["proof"]),
        });
        let market = s(&self.company["market"]);
        if !market.is_empty() {
            c["country"] = json!(market);
        }
        c
    }
    /// Search's competitor shape, from set-up's list (only those with a site).
    pub fn competitors_b(&self) -> Vec<Value> {
        self.competitors
            .iter()
            .filter_map(|c| {
                let d = domain_of(&c["domain"])?;
                Some(json!({ "domain": d, "name": s(&c["name"]), "why": "From your company profile", "on": true }))
            })
            .collect()
    }
    pub fn topics(&self) -> Vec<String> {
        strings(&self.company["topics"])
    }
}

/// `ctx` with its empty parts filled from `from` (both Search context shapes).
pub fn fill(ctx: &Value, from: &Value) -> Value {
    let Some(f) = from.as_object() else {
        return ctx.clone();
    };
    let Some(c) = ctx.as_object() else {
        return from.clone();
    };
    let mut out = c.clone();
    for (k, v) in f {
        if out.get(k).is_none_or(empty) && !empty(v) {
            out.insert(k.clone(), v.clone());
        }
    }
    Value::Object(out)
}

/// Search's context, its empty parts filled from set-up's copy (unchanged when it's complete).
pub async fn context_or_a(db: &PgPool, company: &str, ctx: &Value) -> Value {
    let complete = ["company", "site", "pitch", "offerings", "buyers", "country"]
        .iter()
        .all(|k| !empty(&ctx[*k]));
    if complete {
        return ctx.clone();
    }
    fill(ctx, &load_a(db, company).await.context())
}

/// Search's competitor list, else set-up's.
pub async fn competitors_or_a(db: &PgPool, company: &str, list: &Value) -> Vec<Value> {
    match list.as_array() {
        Some(a) if !a.is_empty() => a.clone(),
        _ => load_a(db, company).await.competitors_b(),
    }
}

// ---- the person's own changes ------------------------------------------------------------------------------------------

/// A field's saved value in the facts' shape.
fn saved_field(a: &A, f: &str) -> Value {
    match f {
        "sell" => a.company.get("pitch").cloned().unwrap_or(json!("")),
        "competitors" => Value::Array(
            a.competitors
                .iter()
                .map(|c| {
                    let mut o =
                        json!({ "name": s(&c["name"]), "guess": c["guess"] == json!(true) });
                    if let Some(d) = domain_of(&c["domain"]) {
                        o["site"] = json!(d);
                    }
                    o
                })
                .collect(),
        ),
        _ => a.company.get(f).cloned().unwrap_or(Value::Null),
    }
}

/// Fields the person changed keep their saved words in a new read; the facts list them as `edited`.
pub async fn keep_edited(db: &PgPool, company: &str, facts: &mut Value) {
    let a = load_a(db, company).await;
    let edited = strings(&a.company["edited"]);
    for f in &edited {
        if FIELDS.contains(&f.as_str()) {
            facts[f.as_str()] = saved_field(&a, f);
        }
    }
    facts["edited"] = json!(edited);
}

// ---- confirming ------------------------------------------------------------------------------------------------

fn slug(x: &str) -> String {
    static NON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").expect("re"));
    NON.replace_all(&x.to_lowercase(), "-")
        .trim_matches('-')
        .to_owned()
}

/// "50-500 employees" → (50, Some(500)); "500+" → (500, None).
fn size_range(size: &str) -> Option<(i64, Option<i64>)> {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(\d[\d,]*)\s*(k)?\s*(?:-|–|to)\s*(\d[\d,]*)\s*(k)?|(\d[\d,]*)\s*(k)?\s*\+")
            .expect("re")
    });
    let n = |d: &str, k: Option<regex::Match>| -> Option<i64> {
        let v: i64 = d.replace(',', "").parse().ok()?;
        Some(if k.is_some() { v * 1000 } else { v })
    };
    let c = R.captures(size)?;
    if let Some(a) = c.get(1) {
        return Some((n(a.as_str(), c.get(2))?, n(c.get(3)?.as_str(), c.get(4))));
    }
    Some((n(c.get(5)?.as_str(), c.get(6))?, None))
}

/// A buyer group as Search's onboarding ICP card (Outbound seeds its ICPs from these).
fn card(b: &Value, market: &str) -> Value {
    let mut c = json!({ "name": s(&b["name"]), "titles": b["titles"].clone() });
    let industry = s(&b["industry"]);
    if !industry.is_empty() {
        c["industries"] = json!([industry]);
    }
    if !market.is_empty() {
        c["countries"] = json!([market]);
    }
    if let Some((lo, hi)) = size_range(&s(&b["size"])) {
        c["employees_min"] = json!(lo);
        if let Some(h) = hi {
            c["employees_max"] = json!(h);
        }
    }
    c
}

/// Save confirmed facts to set-up's copy: the company record (with `edited`: fields the person changed from what the
/// site read found, kept from earlier confirms), ICPs, competitors, brand voice (colour and logo when empty), the
/// workspace's name and domain, and PR's topics when it has none. The fields counted as edited.
pub async fn confirm_a(
    db: &PgPool,
    company: &str,
    facts: &Value,
    edited_in: &[String],
) -> R<Vec<String>> {
    let f = clean_facts(facts);
    let a = try_load_a(db, company).await?;
    let read = super::site_first::last_read(db, company).await?;
    let mut edited: Vec<String> = strings(&a.company["edited"]);
    let mut add = |x: &str| {
        if FIELDS.contains(&x) && !edited.iter().any(|e| e == x) {
            edited.push(x.to_owned());
        }
    };
    for e in edited_in {
        add(e);
    }
    if let Some(r) = read.as_ref().filter(|r| r["facts"].is_object()) {
        let found = clean_facts(&r["facts"]);
        for k in FIELDS {
            if f[k] != found[k] && !(k == "competitors" && same_names(&f[k], &found[k])) {
                add(k);
            }
        }
    }
    let mut c = a.company.as_object().cloned().unwrap_or_default();
    if let Some(n) = f["name"].as_str() {
        c.insert("name".into(), json!(n));
    }
    if let Some(d) = f["site"].as_str() {
        c.insert("site".into(), json!(d));
    }
    c.insert("pitch".into(), f["sell"].clone());
    for k in [
        "market", "buyers", "proof", "tone", "topics", "keywords", "sources",
    ] {
        c.insert(k.into(), f[k].clone());
    }
    c.insert("edited".into(), json!(edited));
    records::put_one(db, company, "frame", "frame.COMPANY", Value::Object(c)).await?;
    if let Some(n) = f["name"].as_str() {
        sqlx::query("update workspaces set name = $2 where id::text = $1")
            .bind(company)
            .bind(n)
            .execute(db)
            .await?;
    }
    if let Some(d) = f["site"].as_str() {
        sqlx::query("update workspaces set domain = $2 where id::text = $1")
            .bind(company)
            .bind(d)
            .execute(db)
            .await?;
    }
    let market = s(&f["market"]);
    let icps: Vec<Value> = f["buyers"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, b)| {
            json!({ "id": format!("b{}", i + 1), "name": b["name"], "titles": strings(&b["titles"]).join(", "),
                    "size": s(&b["size"]), "where": market, "industry": s(&b["industry"]), "usedBy": "" })
        })
        .collect();
    if !icps.is_empty() {
        records::put_list(db, company, "frame", "frame.ICPS", &icps).await?;
    }
    let comps: Vec<Value> = f["competitors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| {
            let d = s(&x["site"]);
            let id = if d.is_empty() { slug(&s(&x["name"])) } else { d.clone() };
            json!({ "id": id, "slug": d.split('.').next().filter(|p| !p.is_empty()).map_or_else(|| slug(&s(&x["name"])), str::to_owned),
                    "name": x["name"], "domain": d, "guess": x["guess"], "shared": 0, "beats": 0, "ai": "" })
        })
        .collect();
    records::put_list(db, company, "frame", "frame.COMPETITORS", &comps).await?;
    // What you sell: the company's offer from the site read, as its first product, when Company brain lists none yet.
    if a.products.is_empty() && !s(&f["sell"]).is_empty() {
        let name = [s(&f["name"]), a.name()]
            .into_iter()
            .find(|x| !x.is_empty())
            .unwrap_or_default();
        let site = s(&f["site"]);
        let row = json!({ "id": "p1", "name": name, "line": f["sell"], "url": site, "price": "" });
        records::put_list(db, company, "frame", "frame.PRODUCTS", &[row]).await?;
    }
    let mut brand = a.brand.as_object().cloned().unwrap_or_default();
    if !s(&f["tone"]).is_empty() {
        brand.insert("voice".into(), f["tone"].clone());
    }
    // The read's brand colour, unless the person already has one: a saved near-white background (a test run's
    // #f7f9fc, taken from theme-color before) is replaced.
    let saved_real = brand
        .get("colours")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .is_some_and(super::site_first::brandable);
    if let Some(col) = f["colour"]
        .as_str()
        .filter(|c| super::site_first::brandable(c))
        && !saved_real
    {
        let mut cs = vec![json!(col)];
        cs.extend(
            brand
                .get("colours")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|c| c.as_str().is_some_and(super::site_first::brandable))
                .cloned(),
        );
        brand.insert("colours".into(), Value::Array(cs));
    }
    if let Some(l) = f["logo"].as_str()
        && brand.get("logo").is_none_or(empty)
    {
        brand.insert("logo".into(), json!(l));
    }
    records::put_one(db, company, "frame", "frame.BRAND", Value::Object(brand)).await?;
    let topics = f["topics"].clone();
    if !empty(&topics) {
        sqlx::query(
            "insert into pr_settings (company_id, doc, updated_at) values ($1, jsonb_build_object('topics', $2::jsonb), now())
             on conflict (company_id) do update set doc = pr_settings.doc || jsonb_build_object('topics', $2::jsonb), updated_at = now()
             where coalesce(jsonb_array_length(case when jsonb_typeof(pr_settings.doc->'topics') = 'array' then pr_settings.doc->'topics' end), 0) = 0",
        )
        .bind(company)
        .bind(&topics)
        .execute(db)
        .await?;
    }
    Ok(edited)
}

/// The same competitors by name (the guess marks may differ: a confirmed one is no longer a guess to the person).
fn same_names(a: &Value, b: &Value) -> bool {
    let names = |v: &Value| -> HashSet<String> {
        v.as_array()
            .into_iter()
            .flatten()
            .map(|c| s(&c["name"]).to_lowercase())
            .collect()
    };
    names(a) == names(b)
}

/// Write confirmed facts into Search's workspace through the step a site read lands with (`applySiteRead`), then
/// make the confirmed words win over an older read's: context, competitors added, topics and ICP cards when empty.
pub fn apply_to_search(e: &mut engine::Cx, st: &mut Value, facts: &Value) -> Result<(), Crash> {
    let f = clean_facts(facts);
    let buyers = f["buyers"].as_array().cloned().unwrap_or_default();
    let buyers_text = buyers.iter().map(describe).collect::<Vec<_>>().join("; ");
    let site = s(&f["site"]);
    let name = s(&f["name"]);
    let sell = s(&f["sell"]);
    let market = s(&f["market"]);
    let steps: Vec<Value> = ["pages", "brand", "sell", "competitors"]
        .iter()
        .map(|k| json!({ "key": k, "label": k, "state": "done" }))
        .collect();
    let job = json!({
        "id": "confirmed", "domain": site, "status": "done", "steps": steps,
        "result": {
            "company": if name.is_empty() { Value::Null } else { json!(name) },
            "pitch": sell, "offerings": if sell.is_empty() { json!([]) } else { json!([{ "name": sell }]) },
            "buyers": buyers_text, "tone": f["tone"],
            "market": if market.is_empty() { Value::Null } else { json!({ "country": market }) },
            "proof": strings(&f["proof"]).iter().map(|p| json!({ "text": p })).collect::<Vec<_>>(),
            "competitors": [],
        },
    });
    engine::act(e, st, "applySiteRead", &[job])?;
    let doc = st
        .as_object_mut()
        .ok_or_else(|| Crash("the workspace isn't an object".into()))?;
    let ctx = doc.entry("context").or_insert(json!({}));
    if !ctx.is_object() {
        *ctx = json!({});
    }
    let c = ctx.as_object_mut().expect("an object");
    let mut put = |k: &str, v: Value| {
        if !empty(&v) {
            c.insert(k.into(), v);
        }
    };
    put("company", json!(name));
    put("site", json!(site));
    put("pitch", json!(sell));
    put(
        "offerings",
        if sell.is_empty() {
            json!([])
        } else {
            json!([sell])
        },
    );
    put("buyers", json!(buyers_text));
    put("voice", f["tone"].clone());
    put("productFacts", f["proof"].clone());
    // The card showed the country and they said it's right (or changed it): chosen, no longer our guess. The language
    // follows the country they picked.
    let new_country = !market.is_empty() && c.get("country") != Some(&json!(market));
    if !market.is_empty() {
        c.shift_remove("countryGuessed");
        c.insert("country".into(), json!(market));
        if let Some(l) = crate::market::main_language(&market).filter(|_| new_country) {
            c.insert("language".into(), json!(l));
        }
    }
    // Competitors: confirmed ones with a site are added (switched on), none removed.
    let list = doc.entry("competitors").or_insert(json!([]));
    if !list.is_array() {
        *list = json!([]);
    }
    let have: HashSet<String> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x["domain"].as_str().map(str::to_lowercase))
        .collect();
    if let Some(l) = list.as_array_mut() {
        for x in f["competitors"].as_array().into_iter().flatten() {
            let Some(d) = x["site"].as_str().filter(|d| !d.is_empty() && *d != site) else {
                continue;
            };
            if !have.contains(d) {
                // Only the first 10 are switched on by themselves: each one watched adds to the paid checks (a site read switched on 42 and
                // Settings said "42 of 10"); the rest are kept, paused (Search › Competitors lists them as not watched).
                let on = l.iter().filter(|c| c["on"] != json!(false)).count()
                    < super::search::COMPETITOR_ASK;
                l.push(
                    json!({ "domain": d, "name": x["name"], "why": "From your website", "on": on }),
                );
            }
        }
    }
    let topics_empty = doc.get("topics").is_none_or(empty);
    if topics_empty {
        let t: Vec<Value> = strings(&f["topics"])
            .iter()
            .map(|t| json!({ "id": format!("t-{}", slug(t)), "name": t, "offering": sell, "why": "From your website", "on": true }))
            .collect();
        doc.insert("topics".into(), json!(t));
    }
    let ob = doc.entry("onboard").or_insert(json!({}));
    if !ob.is_object() {
        *ob = json!({});
    }
    if ob.get("icps").is_none_or(empty) && !buyers.is_empty() {
        let cards: Vec<Value> = buyers.iter().map(|b| card(b, &market)).collect();
        ob["icps"] = json!(cards);
    }
    Ok(())
}

/// Outbound's ICP seeds from set-up's copy: its ICP cards (or confirmed buyer groups) as (name, draft).
pub fn icp_seeds(a: &A) -> Vec<(String, Value)> {
    let market = s(&a.company["market"]);
    a.buyers()
        .iter()
        .filter(|b| !s(&b["name"]).is_empty())
        .map(|b| {
            let titles: Vec<String> = match &b["titles"] {
                Value::String(t) => t.split([',', ';']).map(|x| x.trim().to_owned()).filter(|x| !x.is_empty()).collect(),
                t => strings(t),
            };
            let place = [s(&b["where"]), market.clone()].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
            let mut d = card(&json!({ "name": b["name"], "titles": titles, "industry": b["industry"], "size": b["size"] }), &place);
            d["name"] = json!(js::slice(&s(&b["name"]), 80));
            (js::slice(&s(&b["name"]), 80), d)
        })
        .collect()
}

/// What every agent's chat knows about the company before the person says a word, so it never asks again for
/// what set-up or the site read already holds. Empty when nothing is known yet.
pub async fn chat_line(db: &PgPool, company: &str) -> String {
    let a = load_a(db, company).await;
    let mut out: Vec<String> = vec![];
    let name = a.name();
    let site = a.site();
    if !name.is_empty() || !site.is_empty() {
        out.push(match (name.is_empty(), site.is_empty()) {
            (false, false) => format!("Company: {name} ({site})."),
            (false, true) => format!("Company: {name}."),
            _ => format!("Company site: {site}."),
        });
    }
    let pitch = s(&a.company["pitch"]);
    if !pitch.is_empty() {
        out.push(format!("What it does: {pitch}"));
    }
    let offer: Vec<String> = a
        .products
        .iter()
        .map(|p| a.offer_of(p))
        .filter(|x| !x.is_empty() && *x != pitch)
        .collect();
    if !offer.is_empty() {
        out.push(format!("Sells: {}.", offer.join(", ")));
    }
    let buyers = a.buyers_text();
    if !buyers.is_empty() {
        out.push(format!("Buyers: {buyers}."));
    }
    let rivals: Vec<String> = a
        .competitors
        .iter()
        .map(|c| {
            let n = s(&c["name"]);
            if n.is_empty() { s(&c["domain"]) } else { n }
        })
        .filter(|x| !x.is_empty())
        .take(40)
        .collect();
    if !rivals.is_empty() {
        out.push(format!("Competitors: {}.", rivals.join(", ")));
    }
    let proof = strings(&a.company["proof"]);
    if !proof.is_empty() {
        out.push(format!(
            "Proof: {}.",
            proof.into_iter().take(4).collect::<Vec<_>>().join("; ")
        ));
    }
    let topics = a.topics();
    if !topics.is_empty() {
        out.push(format!(
            "Subjects they already cover: {}.",
            topics.into_iter().take(8).collect::<Vec<_>>().join(", ")
        ));
    }
    let tone = [s(&a.brand["voice"]), s(&a.company["tone"])]
        .into_iter()
        .find(|x| !x.is_empty())
        .unwrap_or_default();
    if !tone.is_empty() {
        out.push(format!("Tone: {tone}."));
    }
    let role = s(&a.company["role"]);
    if !role.is_empty() {
        out.push(format!("The person you work with: {role}."));
    }
    // The website, read in full: which pages, and how to read them (never "paste it here").
    let site = super::site_pages::chat_brief(db, company).await;
    if out.is_empty() {
        return site;
    }
    let known = format!(
        "What you already know about the company (use it; never ask for any of this again):\n{}",
        out.join("\n")
    );
    if site.is_empty() {
        known
    } else {
        format!("{known}\n\n{site}")
    }
}

/// An agent's set-up part nobody saved, from the company profile: the profile is the one source, and a part the person
/// saves for one agent is only an override. Read live, so a later profile edit reaches every
/// agent that hasn't overridden it. None when the profile doesn't hold it yet (the agent asks only then).
pub fn profile_default(a: &A, part: &str) -> Option<Value> {
    let titles = |b: &Value| match &b["titles"] {
        Value::String(t) => js::trim(t).to_owned(),
        t => strings(t).join(", "),
    };
    let buyers: Vec<Value> = a
        .buyers()
        .into_iter()
        .filter(|b| !s(&b["name"]).is_empty() && !titles(b).is_empty())
        .collect();
    let rid = |i: usize| format!("ICP-known-{i}");
    let v = match part {
        "outbound.icps" => json!(buyers
            .iter()
            .enumerate()
            .map(|(i, b)| json!({ "id": rid(i), "count": "", "name": s(&b["name"]), "titles": titles(b), "industry": s(&b["industry"]), "size": s(&b["size"]) }))
            .collect::<Vec<_>>()),
        "abm.icp" => json!(buyers
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let who = [s(&b["industry"]), s(&b["size"])].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
                json!({ "id": rid(i), "name": s(&b["name"]), "who": who, "titles": titles(b), "tam": 0, "crm": 0, "win": "", "deal": "", "cycle": "", "share": "", "signals": "", "samples": [] })
            })
            .collect::<Vec<_>>()),
        "outbound.offers" => {
            let offer = s(&a.company["pitch"]);
            if offer.is_empty() {
                return None;
            }
            json!({ "offer": offer, "link": a.site(), "proof": strings(&a.company["proof"]).join("\n") })
        }
        "linkedin.voice" => {
            let tone = [s(&a.brand["voice"]), s(&a.company["tone"])].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
            if tone.is_empty() && a.topics().is_empty() {
                return None;
            }
            json!({ "tone": tone, "topics": a.topics().join("\n") })
        }
        "pr.topics" => {
            if a.topics().is_empty() {
                return None;
            }
            json!({ "topics": a.topics().join("\n") })
        }
        _ => return None,
    };
    (!empty(&v)).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_and_fill() {
        assert_eq!(size_range("50-500 employees"), Some((50, Some(500))));
        assert_eq!(size_range("1k to 5k"), Some((1000, Some(5000))));
        assert_eq!(size_range("500+"), Some((500, None)));
        assert_eq!(size_range("mid-size"), None);
        let out = fill(
            &json!({ "company": "X", "pitch": "" }),
            &json!({ "company": "Y", "pitch": "P" }),
        );
        assert_eq!(out, json!({ "company": "X", "pitch": "P" }));
        assert_eq!(fill(&Value::Null, &json!({ "a": 1 })), json!({ "a": 1 }));
    }
}
