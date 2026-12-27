//! Target accounts, one list with Outbound (Node `pipeline/abm/accounts.ts`). Suggestions come from Outbound's company
//! records; customers, do-not-contact and competitors can't be picked. Picking writes abm_accounts and fills the buying
//! committee from Outbound's person records at that domain (role judged from the title).
use super::{DAY_MS, Error, Result, classify, iso, new_id, norm_domain, say, score, settings};
use crate::outbound::settings as ob;
use crate::plays::audiences::{list_records, upsert_record};
use crate::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::PgPool;

pub const ROLES: [&str; 5] = [
    "Economic buyer",
    "Champion",
    "User",
    "Technical",
    "Legal / procurement",
];
fn role_titles(role: &str) -> Vec<String> {
    let t: &[&str] = match role {
        "Economic buyer" => &["CEO", "Founder", "CFO", "COO", "VP"],
        "Champion" => &["Head of", "Director"],
        "User" => &["Manager", "Specialist"],
        "Technical" => &["CTO", "Head of Engineering", "IT Manager"],
        _ => &["General Counsel", "Legal Counsel", "Procurement"],
    };
    t.iter().map(|s| s.to_string()).collect()
}
fn s(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
fn cut(x: &str, n: usize) -> String {
    String::from_utf16_lossy(&x.encode_utf16().take(n).collect::<Vec<_>>())
}
fn domain_of(r: &Value) -> String {
    let a = &r["attrs"];
    norm_domain(if a["domain"].is_null() {
        &r["key"]
    } else {
        &a["domain"]
    })
}
/// `String(r.name ?? a.company ?? fallback)`.
fn name_of(r: &Value, fallback: &str) -> String {
    for v in [&r["name"], &r["attrs"]["company"]] {
        if !v.is_null() {
            return js::string(v);
        }
    }
    fallback.to_owned()
}

/// Up to 60 companies to pick from, best first (`total`: how many there are). Customers, do-not-contact, competitors and already-picked ones left out.
pub async fn suggestions(db: &PgPool, company: &str) -> Result<Value> {
    let st = settings::get(db, company).await?;
    let recs = list_records(db, company, "company", &[], 5000).await?;
    let excluded = ob::excluded_domains(db, company).await?;
    let picked: Vec<String> = sqlx::query_scalar(
        "select domain from abm_accounts where company_id = $1 and excluded is distinct from 'removed'",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    let comp = settings::strings(&st["competitors"]);
    let mut out: Vec<(u8, f64, String, Value)> = vec![];
    let mut left = vec![];
    for r in &recs.rows {
        let a = &r["attrs"];
        let domain = domain_of(r);
        if domain.is_empty() || picked.contains(&domain) {
            continue;
        }
        let name = name_of(r, &domain);
        if score::is_yes(&a["customer"]) {
            left.push(json!({ "domain": domain, "name": name, "why": "Customer" }));
            continue;
        }
        if score::is_yes(&a["dnc"]) || excluded.contains(&domain) {
            left.push(json!({ "domain": domain, "name": name, "why": "Do not contact" }));
            continue;
        }
        if comp.contains(&domain) || score::is_yes(&a["competitor"]) {
            left.push(json!({ "domain": domain, "name": name, "why": "Competitor" }));
            continue;
        }
        let f = js::to_number(&a["fit_score"]);
        let fit = f.is_finite().then(|| (f * 100. + 0.5).floor());
        if a["fit"] == "drop" {
            continue;
        }
        let stage = s(&a["deal_stage"]).to_lowercase();
        let (source, rank) = if score::open_deal_in(a) {
            ("open-deal", 1)
        } else if stage.contains("lost") {
            ("closed-lost", 2)
        } else if s(&a["list"]).to_lowercase() == "target" {
            ("target", 0)
        } else if a["fit"] == "keep" {
            ("fit", 3)
        } else {
            ("record", 4)
        };
        let why = match source {
            "open-deal" => "Open deal".to_owned(),
            "closed-lost" => "Closed-lost".to_owned(),
            "target" => "On your target list".to_owned(),
            _ => fit.map_or("In Outbound".to_owned(), |f| format!("Fits your ICP · {f}")),
        };
        let emp = js::to_number(&a["employees"]);
        let v = json!({ "entityId": s(&r["id"]), "domain": domain, "name": name, "why": why, "fit": fit.map(js::jnum), "source": source,
            "employees": if emp.is_finite() && emp != 0. { js::jnum(emp) } else { Value::Null }, "industry": s(&a["industry"]) });
        out.push((rank, fit.unwrap_or(-1.), name, v));
    }
    out.sort_by(|x, y| {
        x.0.cmp(&y.0)
            .then(y.1.partial_cmp(&x.1).unwrap_or(std::cmp::Ordering::Equal))
            .then(x.2.to_lowercase().cmp(&y.2.to_lowercase()))
    });
    Ok(json!({
        "total": out.len(),
        "suggestions": out.into_iter().take(60).map(|x| x.3).collect::<Vec<_>>(),
        "left": left.into_iter().take(30).collect::<Vec<_>>(),
    }))
}

struct Clean {
    entity: Option<String>,
    domain: String,
    name: String,
    tier: i32,
    owner: Option<String>,
}

/// Add accounts. Tier 1 is capped; a list that would pass `LIST_HARD_MAX` is refused whole, saying by how many (nothing
/// is ever left out quietly). Customers and competitors are refused.
pub async fn pick(db: &PgPool, company: &str, by: &str, picks: &[Value]) -> Result<Value> {
    if picks.is_empty() {
        return say(400, "Pick at least one account");
    }
    let st = settings::get(db, company).await?;
    let recs = list_records(db, company, "company", &[], 5000).await?;
    let excluded = ob::excluded_domains(db, company).await?;
    let comp = settings::strings(&st["competitors"]);
    // By id and by website, so 2,000 picks don't each walk every record.
    let mut by_id = std::collections::HashMap::new();
    let mut by_domain = std::collections::HashMap::new();
    for r in &recs.rows {
        by_id.entry(s(&r["id"])).or_insert(r);
        by_domain.entry(domain_of(r)).or_insert(r);
    }
    let mut clean: Vec<Clean> = vec![];
    let mut seen = std::collections::HashSet::new();
    for p in picks {
        let rec = (!p["entityId"].is_null() && js::truthy(&p["entityId"]))
            .then(|| by_id.get(&s(&p["entityId"])))
            .flatten()
            .or_else(|| by_domain.get(&norm_domain(&p["domain"])))
            .copied();
        let domain = match rec {
            Some(r) => domain_of(r),
            None => norm_domain(&p["domain"]),
        };
        if domain.is_empty() {
            return say(400, "One of those has no website");
        }
        if !seen.insert(domain.clone()) {
            continue;
        }
        let empty = json!({});
        let a = rec.map_or(&empty, |r| &r["attrs"]);
        let label = rec.map_or(domain.clone(), |r| {
            name_of(&json!({"name": r["name"]}), &domain)
        });
        if score::is_yes(&a["customer"]) {
            return say(422, format!("{label} is a customer"));
        }
        if comp.contains(&domain) || score::is_yes(&a["competitor"]) {
            return say(422, format!("{label} is a competitor"));
        }
        if excluded.contains(&domain) {
            return say(422, format!("{label} is on your do-not-contact list"));
        }
        let t = js::to_number(&p["tier"]);
        let tier = if [1., 2., 3.].contains(&t) {
            t as i32
        } else {
            3
        };
        let owner = js::trim(&s(&p["owner"])).to_lowercase();
        clean.push(Clean {
            entity: rec.map(|r| s(&r["id"])),
            name: rec.map_or(domain.clone(), |r| name_of(r, &domain)),
            domain,
            tier,
            owner: (!owner.is_empty()).then_some(owner),
        });
    }
    let mut tx = db.begin().await?;
    sqlx::query("select pg_advisory_xact_lock(hashtext($1))")
        .bind(format!("abm_pick:{company}"))
        .execute(&mut *tx)
        .await?;
    // From a chat tool: only while its run still holds its job.
    crate::b::runs::owned_in(&mut tx).await?;
    let cur: Vec<(String, i32)> = sqlx::query_as(
        "select domain, tier from abm_accounts where company_id = $1 and excluded is distinct from 'removed'",
    )
    .bind(company)
    .fetch_all(&mut *tx)
    .await?;
    let on_list: std::collections::HashSet<&str> = cur.iter().map(|c| c.0.as_str()).collect();
    let fresh: Vec<&Clean> = clean
        .iter()
        .filter(|x| !on_list.contains(x.domain.as_str()))
        .collect();
    let t1 = cur.iter().filter(|x| x.1 == 1).count() + fresh.iter().filter(|x| x.tier == 1).count();
    let max1 = settings::n(&st, "tier1Max");
    if t1 as f64 > max1 {
        return say(
            422,
            format!("Tier 1 is capped at {} accounts", js::num_str(max1)),
        );
    }
    let over = (cur.len() + fresh.len()).saturating_sub(settings::LIST_HARD_MAX);
    if over > 0 {
        return say(
            422,
            format!(
                "The list holds up to 2,000 accounts and has {}. Pick {over} fewer; none were added",
                cur.len()
            ),
        );
    }
    let mut ids: Vec<(String, &str)> = vec![];
    for x in fresh {
        let id: String = sqlx::query_scalar(
            "insert into abm_accounts (id, company_id, entity_id, domain, name, tier, owner_email, added_by) values ($1,$2,$3,$4,$5,$6,$7,$8)
             on conflict (company_id, domain) do update set excluded = null, tier = excluded.tier, owner_email = coalesce(excluded.owner_email, abm_accounts.owner_email),
               entity_id = coalesce(excluded.entity_id, abm_accounts.entity_id), added_at = now()
             returning id",
        )
        .bind(new_id("ac"))
        .bind(company)
        .bind(&x.entity)
        .bind(&x.domain)
        .bind(cut(&x.name, 200))
        .bind(x.tier)
        .bind(&x.owner)
        .bind(by)
        .fetch_one(&mut *tx)
        .await?;
        ids.push((id, x.domain.as_str()));
    }
    tx.commit().await?;
    // Only accounts Outbound knows people at have a committee to fill.
    let known: std::collections::HashSet<String> = sqlx::query_scalar(
        "select distinct lower(attrs->>'domain') from entities where workspace_id::text = $1 and kind = 'person' and attrs->>'domain' is not null",
    )
    .bind(company)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    for (id, _) in ids.iter().filter(|x| known.contains(x.1)) {
        if let Err(e) = fill_committee(db, company, id).await {
            eprintln!("abm committee {id}: {e}");
        }
    }
    if !ids.is_empty() {
        score::recompute(db, company, None).await?;
    }
    Ok(json!({ "added": ids.len(), "accounts": list(db, company).await? }))
}

/// Outbound's person records at the account's domain become the committee; each role judged from the title.
pub async fn fill_committee(db: &PgPool, company: &str, account: &str) -> Result<usize> {
    let domain: Option<String> =
        sqlx::query_scalar("select domain from abm_accounts where id = $1 and company_id = $2")
            .bind(account)
            .bind(company)
            .fetch_optional(db)
            .await?;
    let Some(domain) = domain else { return Ok(0) };
    let recs = list_records(
        db,
        company,
        "person",
        &[json!({ "field": "domain", "op": "is", "value": domain })],
        50,
    )
    .await?;
    let mut n = 0;
    for r in &recs.rows {
        let at = &r["attrs"];
        let raw = if r["name"].is_null() {
            &at["full_name"]
        } else {
            &r["name"]
        };
        let name = js::trim(&s(raw)).to_owned();
        if name.is_empty() {
            continue;
        }
        let email = (!at["email"].is_null() && js::truthy(&at["email"]))
            .then(|| s(&at["email"]).to_lowercase());
        let linkedin = (!at["linkedin"].is_null()).then(|| s(&at["linkedin"]));
        // Fenced inside a chat tool call.
        let mut tx = db.begin().await?;
        crate::b::runs::owned_in(&mut tx).await?;
        let id: Option<String> = sqlx::query_scalar(
            "insert into abm_people (id, company_id, account_id, entity_id, name, title, email, linkedin, past_champion, source)
             values ($1,$2,$3,$4,$5,$6,$7,$8,$9,'outbound') on conflict (company_id, account_id, name) do nothing returning id",
        )
        .bind(new_id("pp"))
        .bind(company)
        .bind(account)
        .bind(s(&r["id"]))
        .bind(cut(&name, 160))
        .bind(cut(&s(&at["title"]), 160))
        .bind(email)
        .bind(linkedin)
        .bind(score::is_yes(&at["customer"]) || score::is_yes(&at["champion"]))
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        if let Some(id) = id {
            n += 1;
            let _ = judge_role(db, company, &id).await;
        }
    }
    Ok(n)
}

/// The judge picks one of the five roles from the title (no title → no role).
pub async fn judge_role(db: &PgPool, company: &str, person: &str) -> Result<Option<String>> {
    let title: Option<String> =
        sqlx::query_scalar("select title from abm_people where id = $1 and company_id = $2")
            .bind(person)
            .bind(company)
            .fetch_optional(db)
            .await?;
    let Some(title) = title.filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    let labels: Vec<String> = ROLES.iter().map(|r| r.to_string()).collect();
    let (label, _) = classify(
        "Which role does this person most likely play when their company buys B2B software? Economic buyer signs off budget; Champion pushes for it internally; User uses it day to day; Technical checks fit and security; Legal / procurement handles contracts and purchasing.",
        &labels,
        vec![("job_title".into(), json!(title))],
        company,
    )
    .await?;
    // After the AI: fenced inside a chat tool call.
    let mut tx = db.begin().await?;
    crate::b::runs::owned_in(&mut tx).await?;
    sqlx::query(
        "update abm_people set role = $3, role_source = 'judged' where id = $1 and company_id = $2 and coalesce(role_source, '') <> 'set'",
    )
    .bind(person)
    .bind(company)
    .bind(&label)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(label))
}

pub async fn set_role(db: &PgPool, company: &str, person: &str, role: Option<&str>) -> Result<()> {
    if let Some(r) = role
        && !ROLES.contains(&r)
    {
        return say(400, "Pick a role");
    }
    let r = sqlx::query(
        "update abm_people set role = $3, role_source = 'set' where id = $1 and company_id = $2",
    )
    .bind(person)
    .bind(company)
    .bind(role)
    .execute(db)
    .await?;
    if r.rows_affected() == 0 {
        return say(404, "Not found");
    }
    Ok(())
}

/// Which of the five roles are filled, and which are missing.
pub fn coverage(roles: &[Option<String>]) -> Value {
    let filled: Vec<&str> = ROLES
        .iter()
        .copied()
        .filter(|r| roles.iter().any(|x| x.as_deref() == Some(*r)))
        .collect();
    let missing: Vec<&str> = ROLES
        .iter()
        .copied()
        .filter(|r| !filled.contains(r))
        .collect();
    json!({ "filled": filled, "missing": missing })
}

fn pick_person(x: &Value) -> Option<(String, String, Option<String>, Option<String>)> {
    let first_of = |keys: &[&str]| keys.iter().map(|k| &x[*k]).find(|v| !v.is_null()).cloned();
    let name = match first_of(&["name", "full_name"]) {
        Some(v) => s(&v),
        None => [&x["first_name"], &x["last_name"]]
            .into_iter()
            .filter(|v| js::truthy(v))
            .map(s)
            .collect::<Vec<_>>()
            .join(" "),
    };
    let name = js::trim(&name).to_owned();
    if name.is_empty() {
        return None;
    }
    let title = first_of(&["title", "job_title", "headline"]).map_or(String::new(), |v| s(&v));
    let linkedin = first_of(&["linkedin_url", "linkedin", "profile_url"]).map(|v| s(&v));
    let email = first_of(&["email"]).map(|v| s(&v));
    Some((name, title, linkedin, email))
}

/// Search for people in one missing role at the account. Cost held first; settled at the real cost; refunded on failure.
pub async fn find_people(
    db: &PgPool,
    company: &str,
    user: &str,
    account: &str,
    role: &str,
) -> Result<Value> {
    if !ROLES.contains(&role) {
        return say(400, "Pick a role");
    }
    let domain: Option<String> = sqlx::query_scalar(
        "select domain from abm_accounts where id = $1 and company_id = $2 and excluded is distinct from 'removed'",
    )
    .bind(account)
    .bind(company)
    .fetch_optional(db)
    .await?;
    let Some(domain) = domain else {
        return say(404, "Not found");
    };
    let mut titles = role_titles(role);
    if role == "Champion" {
        // The titles of the ICPs this account is for.
        let icp = crate::abm_flow::icps::merged(
            &crate::abm_flow::icps::icps_for_domain(db, company, &domain).await,
        );
        let mine = settings::strings(&icp["titles"]);
        if !mine.is_empty() {
            titles = mine.into_iter().chain(titles).collect();
        }
    }
    let c = super::credits();
    let reference = format!("find:{account}:{role}");
    let hold = gtm_engine::ledger::reserve(
        db,
        gtm_engine::ledger::Reserve {
            company,
            user,
            agent: "abm",
            action_key: "abm.find_people",
            units: 1.,
            reference: &reference,
            credits: None,
            why: "",
        },
        c,
    )
    .await?;
    let run = async {
        let p = crate::outbound::providers_from_env()
            .ok_or_else(|| Error::Other("Live data isn't connected yet.".into()))?;
        let day = chrono::Utc::now().format("%Y-%m-%d");
        let mut o =
            gtm_providers::CallOptions::new(company, format!("abm-find:{account}:{role}:{day}"));
        o.max_cost_usd = Some(0.01);
        let mut attempts = gtm_providers::Attempts::default();
        let r = p
            .call(
                "treg.people.search",
                &json!({ "company_domain": domain, "title": titles[0], "limit": 3 }),
                &o,
                &mut attempts,
                chrono::Utc::now().timestamp_millis(),
            )
            .await
            .map_err(|e| Error::Other(e.0))?;
        if r.status >= 400 || r.treg_error {
            return Err(Error::Other(
                "Couldn't search for people. Try again.".into(),
            ));
        }
        let rows = r
            .body
            .pointer("/output/people")
            .or_else(|| r.body.get("people"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut found = 0;
        for (name, title, linkedin, email) in rows.iter().filter_map(pick_person) {
            let ins = sqlx::query(
                "insert into abm_people (id, company_id, account_id, name, title, email, linkedin, role, role_source, source) values ($1,$2,$3,$4,$5,$6,$7,$8,'search','search')
                 on conflict (company_id, account_id, name) do nothing",
            )
            .bind(new_id("pp"))
            .bind(company)
            .bind(account)
            .bind(cut(&name, 160))
            .bind(cut(&title, 160))
            .bind(email.filter(|e| !e.is_empty()).map(|e| e.to_lowercase()))
            .bind(linkedin)
            .bind(role)
            .execute(db)
            .await?;
            found += ins.rows_affected();
        }
        Ok::<_, Error>((found, r.cost_usd))
    };
    match run.await {
        Ok((found, usd)) => {
            gtm_engine::ledger::settle(db, &hold.id.to_string(), usd, None, None, None, c).await?;
            if found > 0 {
                score::recompute(db, company, Some(account)).await?;
            }
            Ok(json!({ "found": found, "people": committee_of(db, company, account).await? }))
        }
        Err(e) => {
            let _ = gtm_engine::ledger::refund(db, &hold.id.to_string()).await;
            eprintln!("abm find people {account}: {e}");
            say(503, "That search didn't work this time. Try again.")
        }
    }
}

pub async fn committee_of(db: &PgPool, company: &str, account: &str) -> Result<Vec<Value>> {
    let sql = format!(
        "select jsonb_build_object('id', p.id, 'entity_id', p.entity_id, 'name', p.name, 'title', p.title, 'email', p.email, 'linkedin', p.linkedin,
           'role', p.role, 'role_source', p.role_source, 'past_champion', p.past_champion, 'replied_at', {}, 'source', p.source, 'dnc', p.dnc,
           'left_at', {}, 'email_status', e.attrs->>'email_status')
         from abm_people p left join entities e on e.id::text = p.entity_id where p.company_id = $1 and p.account_id = $2 order by p.role nulls last, p.name",
        iso("p.replied_at"),
        iso("p.left_at")
    );
    Ok(sqlx::query_scalar(&sql)
        .bind(company)
        .bind(account)
        .fetch_all(db)
        .await?)
}

/// Add a committee member by hand. They also become an Outbound person record at the account's domain.
pub async fn add_person(db: &PgPool, company: &str, account: &str, b: &Value) -> Result<Value> {
    let a: Option<(String, String)> = sqlx::query_as(
        "select domain, name from abm_accounts where id = $1 and company_id = $2 and excluded is distinct from 'removed'",
    )
    .bind(account)
    .bind(company)
    .fetch_optional(db)
    .await?;
    let Some((domain, acc_name)) = a else {
        return say(404, "Not found");
    };
    let name = cut(js::trim(&s(&b["name"])), 160);
    let name = js::trim(&name).to_owned();
    if name.is_empty() {
        return say(400, "Add a name");
    }
    let email = js::trim(&s(&b["email"])).to_lowercase();
    if !email.is_empty() && !settings::email_ok(&email) {
        return say(400, "That email doesn't look right");
    }
    let role = ROLES
        .iter()
        .find(|r| s(&b["role"]) == **r)
        .map(|r| r.to_string());
    let title = cut(&s(&b["title"]), 160);
    let mut f = Map::new();
    f.insert("full_name".into(), json!(name));
    f.insert("title".into(), json!(title));
    f.insert("company".into(), json!(acc_name));
    f.insert("domain".into(), json!(domain));
    f.insert(
        "email".into(),
        if email.is_empty() {
            Value::Null
        } else {
            json!(email)
        },
    );
    f.insert(
        "email_status".into(),
        if email.is_empty() {
            Value::Null
        } else {
            json!("found")
        },
    );
    let key = if email.is_empty() {
        format!("{name}@{domain}")
    } else {
        email.clone()
    };
    let (rec, _) = upsert_record(db, company, "person", &key, Some(&name), &f).await?;
    let id: String = sqlx::query_scalar(
        "insert into abm_people (id, company_id, account_id, entity_id, name, title, email, role, role_source, source) values ($1,$2,$3,$4,$5,$6,$7,$8,$9,'manual')
         on conflict (company_id, account_id, name) do update set title = excluded.title, email = coalesce(excluded.email, abm_people.email),
           role = coalesce(excluded.role, abm_people.role), entity_id = excluded.entity_id returning id",
    )
    .bind(new_id("pp"))
    .bind(company)
    .bind(account)
    .bind(&rec)
    .bind(&name)
    .bind(&title)
    .bind((!email.is_empty()).then_some(&email))
    .bind(&role)
    .bind(role.as_ref().map(|_| "set"))
    .fetch_one(db)
    .await?;
    if role.is_none() {
        let _ = judge_role(db, company, &id).await;
    }
    score::recompute(db, company, Some(account)).await?;
    Ok(committee_of(db, company, account)
        .await?
        .into_iter()
        .find(|p| p["id"] == id.as_str())
        .unwrap_or(Value::Null))
}

const OPEN: &str = "('writing','waiting_ai','failed','review','open')";

/// Role, do not contact (also on Outbound's list) and "left the company" for one committee member.
pub async fn set_person(db: &PgPool, company: &str, person: &str, b: &Value) -> Result<()> {
    let p: Option<(Option<String>, String)> = sqlx::query_as(
        "select email, account_id from abm_people where id = $1 and company_id = $2",
    )
    .bind(person)
    .bind(company)
    .fetch_optional(db)
    .await?;
    let Some((email, account)) = p else {
        return say(404, "Not found");
    };
    if let Some(r) = b.get("role") {
        let role = if r.is_null() { None } else { Some(s(r)) };
        set_role(db, company, person, role.as_deref()).await?;
    }
    if let Some(d) = b.get("dnc") {
        let on = js::truthy(d);
        sqlx::query("update abm_people set dnc = $3 where id = $1 and company_id = $2")
            .bind(person)
            .bind(company)
            .bind(on)
            .execute(db)
            .await?;
        if on {
            if let Some(e) = email.filter(|e| !e.is_empty()) {
                ob::add_do_not_contact(db, company, &[json!(e)]).await?;
            }
            sqlx::query(&format!(
                "update abm_actions set status = 'skipped', error = 'Do not contact' where company_id = $1 and person_id = $2 and status in {OPEN}"
            ))
            .bind(company)
            .bind(person)
            .execute(db)
            .await?;
        }
    }
    if let Some(l) = b.get("left") {
        let on = js::truthy(l);
        sqlx::query("update abm_people set left_at = case when $3 then now() else null end where id = $1 and company_id = $2")
            .bind(person)
            .bind(company)
            .bind(on)
            .execute(db)
            .await?;
        if on {
            sqlx::query(&format!(
                "update abm_actions set status = 'skipped', error = 'Left the company' where company_id = $1 and person_id = $2 and status in {OPEN}"
            ))
            .bind(company)
            .bind(person)
            .execute(db)
            .await?;
        }
    }
    score::recompute(db, company, Some(&account)).await?;
    Ok(())
}

/// The list for Accounts: tier, stage, score with trend, top signal, coverage, owner, last activity.
pub async fn list(db: &PgPool, company: &str) -> Result<Vec<Value>> {
    let sql = format!(
        "select jsonb_build_object('id', a.id, 'entityId', a.entity_id, 'domain', a.domain, 'name', a.name, 'tier', a.tier, 'owner', a.owner_email,
           'stage', a.stage, 'stageSince', {}, 'daysInStage', floor(extract(epoch from now() - a.stage_since) * 1000 / {DAY_MS})::int8,
           'score', a.score, 'delta', a.score - a.score_7d, 'lastSignalAt', {}, 'excluded', a.excluded, 'manualStage', a.manual_stage,
           'people', (select count(*) from abm_people p where p.account_id = a.id),
           'roles', (select coalesce(jsonb_agg(distinct p.role) filter (where p.role is not null and not p.dnc and p.left_at is null), '[]') from abm_people p where p.account_id = a.id),
           'top', (select jsonb_build_object('kind', s.kind, 'at', {}, 'detail', s.detail) from abm_signals s where s.account_id = a.id order by s.weight desc, s.at desc limit 1))
         from abm_accounts a where a.company_id = $1 and a.excluded is distinct from 'removed' order by a.tier, a.score desc, a.name",
        iso("a.stage_since"),
        iso("a.last_signal_at"),
        iso("s.at"),
    );
    let rows: Vec<Value> = sqlx::query_scalar(&sql).bind(company).fetch_all(db).await?;
    Ok(rows
        .into_iter()
        .map(|mut a| {
            let roles: Vec<Option<String>> = a["roles"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| r.as_str().map(str::to_owned))
                .collect();
            let o = a.as_object_mut().expect("object");
            o.remove("roles");
            let top = o.remove("top").unwrap_or(Value::Null);
            o.insert("coverage".into(), coverage(&roles));
            o.insert("top".into(), top);
            a
        })
        .collect())
}

pub async fn get(db: &PgPool, company: &str, account: &str) -> Result<Value> {
    match list(db, company)
        .await?
        .into_iter()
        .find(|x| x["id"] == account)
    {
        Some(a) => Ok(a),
        None => say(404, "Not found"),
    }
}

pub async fn update(db: &PgPool, company: &str, account: &str, patch: &Value) -> Result<Value> {
    let st = settings::get(db, company).await?;
    let tier: Option<i32> = sqlx::query_scalar(
        "select tier from abm_accounts where id = $1 and company_id = $2 and excluded is distinct from 'removed'",
    )
    .bind(account)
    .bind(company)
    .fetch_optional(db)
    .await?;
    let Some(cur) = tier else {
        return say(404, "Not found");
    };
    if let Some(t) = patch.get("tier") {
        let t = js::to_number(t);
        if ![1., 2., 3.].contains(&t) {
            return say(400, "Pick tier 1, 2 or 3");
        }
        if t == 1. && cur != 1 {
            let n: i64 = sqlx::query_scalar(
                "select count(*)::int8 from abm_accounts where company_id = $1 and tier = 1 and excluded is distinct from 'removed'",
            )
            .bind(company)
            .fetch_one(db)
            .await?;
            let max1 = settings::n(&st, "tier1Max");
            if n as f64 >= max1 {
                return say(
                    422,
                    format!("Tier 1 is capped at {} accounts", js::num_str(max1)),
                );
            }
        }
        let mut tx = db.begin().await?;
        crate::b::runs::owned_in(&mut tx).await?;
        sqlx::query("update abm_accounts set tier = $3 where id = $1 and company_id = $2")
            .bind(account)
            .bind(company)
            .bind(t as i32)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }
    if let Some(o) = patch.get("owner") {
        let o = js::trim(&s(o)).to_lowercase();
        sqlx::query("update abm_accounts set owner_email = $3 where id = $1 and company_id = $2")
            .bind(account)
            .bind(company)
            .bind((!o.is_empty()).then_some(o))
            .execute(db)
            .await?;
    }
    if let Some(o) = patch.get("opportunity") {
        sqlx::query("update abm_accounts set manual_stage = $3 where id = $1 and company_id = $2")
            .bind(account)
            .bind(company)
            .bind(js::truthy(o).then_some("opportunity"))
            .execute(db)
            .await?;
        score::recompute(db, company, Some(account)).await?;
    }
    get(db, company, account).await
}

pub async fn remove(db: &PgPool, company: &str, account: &str) -> Result<()> {
    let r = sqlx::query(
        "update abm_accounts set excluded = 'removed' where id = $1 and company_id = $2",
    )
    .bind(account)
    .bind(company)
    .execute(db)
    .await?;
    if r.rows_affected() == 0 {
        return say(404, "Not found");
    }
    sqlx::query(
        "update abm_actions set status = 'stopped', error = 'Account removed' where company_id = $1 and account_id = $2
         and status in ('writing','waiting_ai','review','open')",
    )
    .bind(company)
    .bind(account)
    .execute(db)
    .await?;
    Ok(())
}
