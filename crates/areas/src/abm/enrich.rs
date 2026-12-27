//! Weekly account signals per target account (Node `pipeline/abm/enrich.ts`): hiring for the roles they sell to,
//! funding (90 days) and news (30 days); then past champions changing jobs. Cost: `abm.signal_refresh` per account
//! and `abm.job_change` per person, held first, settled at the real cost, refunded when every call failed.
use super::ctx::Ctx;
use super::{DAY_MS, Result, norm_domain, signals};
use crate::toolkit::js;
use gtm_engine::ledger;
use serde_json::{Value, json};

const MAX_JOB_CHECKS: usize = 20;

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
fn recent(v: &Value, days: i64) -> bool {
    let s = if v.is_null() {
        String::new()
    } else {
        js::string(v)
    };
    js::parse_date(&s).is_some_and(|t| {
        let t = t as i64;
        now_ms() - t <= days * DAY_MS && t <= now_ms() + DAY_MS
    })
}
fn at_of(v: &Value) -> Option<chrono::DateTime<chrono::Utc>> {
    js::parse_date(&js::string(v)).and_then(|t| chrono::DateTime::from_timestamp_millis(t as i64))
}
fn first<'a>(v: &'a Value, keys: &[&str]) -> &'a Value {
    keys.iter()
        .map(|k| &v[*k])
        .find(|x| !x.is_null())
        .unwrap_or(&Value::Null)
}

async fn hold(c: &Ctx, company: &str, user: &str, key: &str, reference: &str) -> Result<String> {
    let r = ledger::reserve(
        &c.db,
        ledger::Reserve {
            company,
            user,
            agent: "abm",
            action_key: key,
            units: 1.,
            reference,
            credits: None,
            why: "",
        },
        c.credits,
    )
    .await?;
    Ok(r.id.to_string())
}

/// One paid read: (body when it answered, its cost).
async fn call(
    c: &Ctx,
    company: &str,
    ep: &str,
    input: Value,
    get: bool,
    key: String,
    max: f64,
) -> (Option<Value>, f64) {
    let Some(p) = &c.providers else {
        return (None, 0.);
    };
    let mut o = gtm_providers::CallOptions::new(company, key);
    o.max_cost_usd = Some(max);
    if get {
        o.method = reqwest::Method::GET;
    }
    let mut attempts = gtm_providers::Attempts::default();
    match p.call(ep, &input, &o, &mut attempts, now_ms()).await {
        Ok(r) if r.status < 400 && !r.treg_error && !r.pending => (Some(r.body), r.cost_usd),
        Ok(r) => (None, r.cost_usd),
        Err(_) => (None, 0.),
    }
}

/// The words of the ICP job titles a domain's account is for (the app's `wordsFor`).
async fn role_words_for(db: &sqlx::PgPool, company: &str, domain: &str) -> Vec<String> {
    let icp = crate::abm_flow::icps::merged(
        &crate::abm_flow::icps::icps_for_domain(db, company, domain).await,
    );
    super::settings::strings(&icp["titles"])
        .iter()
        .flat_map(|t| {
            t.to_lowercase()
                .split(js::is_ws)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .filter(|w| {
            w.encode_utf16().count() > 3
                && !["head", "lead", "senior", "manager", "director"]
                    .iter()
                    .any(|x| w.contains(x))
        })
        .collect()
}
/// Hiring, funding and news for accounts not refreshed in the last 6 days, 200 a run (the spend this has always been):
/// tier 1 first, then whoever has waited longest, so on a longer list everyone gets a turn; then past champions' job changes.
pub async fn refresh_company(
    c: &Ctx,
    company: &str,
    user: Option<&str>,
    force: bool,
) -> Result<Value> {
    let db = &c.db;
    let user = user.unwrap_or("system");
    let week = signals::iso_week(chrono::Utc::now());
    let accounts: Vec<(String, String)> = sqlx::query_as("select id, domain from abm_accounts where company_id = $1 and excluded is null
        and ($2 or enriched_at is null or enriched_at < now() - interval '6 days') order by (tier = 1) desc, enriched_at nulls first, tier, score desc limit 200")
        .bind(company).bind(force).fetch_all(db).await?;
    let any_role = regex::Regex::new(r"(?i)sales|marketing|growth|operations|revops").expect("re");
    let (mut sigs, mut done) = (0, 0);
    for (id, domain) in &accounts {
        let role_words = role_words_for(db, company, domain).await;
        let h = hold(
            c,
            company,
            user,
            "abm.signal_refresh",
            &format!("refresh:{id}:{week}"),
        )
        .await?;
        let (mut usd, mut ok) = (0., 0);
        // Their own public job board first (free: Greenhouse, Lever, Ashby, Workable); the paid search only without one.
        let free = super::job_boards::free_jobs(db, domain).await;
        if free.is_some() {
            ok += 1;
        }
        let mut read = async |ep: &str, input: Value, get: bool| {
            let (b, cost) = call(
                c,
                company,
                ep,
                input,
                get,
                format!("abm:{ep}:{domain}:{week}"),
                0.04,
            )
            .await;
            usd += cost;
            if b.is_some() {
                ok += 1;
            }
            b.unwrap_or(Value::Null)
        };
        let list: Vec<Value> = match &free {
            Some((_, jobs)) => jobs
                .iter()
                .map(|j| json!({ "title": j.title, "url": j.url, "date_posted": j.posted_at }))
                .collect(),
            None => {
                let jobs = read(
                    "treg.companies.jobs.search",
                    json!({ "domain": domain, "limit": 10 }),
                    false,
                )
                .await;
                jobs.pointer("/output/jobs")
                    .or_else(|| jobs.get("jobs"))
                    .and_then(Value::as_array)
                    .map(|a| a.iter().take(10).cloned().collect())
                    .unwrap_or_default()
            }
        };
        for j in list.iter().take(if free.is_some() { 200 } else { 10 }) {
            let title = js::string(first(j, &["title", "job_title"]));
            let title = if first(j, &["title", "job_title"]).is_null() {
                String::new()
            } else {
                title
            };
            let posted = first(
                j,
                &[
                    "date_posted",
                    "posted_at",
                    "published_at",
                    "first_seen_at",
                    "created_at",
                ],
            );
            let low = title.to_lowercase();
            let hit = if role_words.is_empty() {
                any_role.is_match(&title)
            } else {
                role_words.iter().any(|w| low.contains(w.as_str()))
            };
            if title.is_empty() || !hit || (js::truthy(posted) && !recent(posted, 30)) {
                continue;
            }
            let url = first(j, &["url", "job_url"]).clone();
            if signals::add_signal(
                db,
                company,
                signals::NewSignal {
                    account: Some(id),
                    domain: Some(domain),
                    person: None,
                    kind: "hiring",
                    at: if js::truthy(posted) {
                        at_of(posted)
                    } else {
                        None
                    },
                    source: if free.is_some() { "careers page" } else { "enrich" },
                    detail: match &free {
                        Some((board, _)) => json!({ "title": js::slice(&title, 160), "url": url, "from": format!("Their {} job board", super::job_boards::board_name(board)), "cost": "Free" }),
                        None => json!({ "title": js::slice(&title, 160), "url": url }),
                    },
                    dedupe_key: format!("hiring:{id}:{}", js::slice(&low, 80)),
                },
                true,
            )
            .await?
            .is_some()
            {
                sigs += 1;
            }
        }
        let fund = read(
            "aviato.companies.funding_rounds",
            json!({ "website": domain, "perPage": 3, "page": 0 }),
            true,
        )
        .await;
        let rounds = fund
            .get("fundingRounds")
            .or_else(|| fund.pointer("/output/fundingRounds"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for r in &rounds {
            if !recent(&r["announcedOn"], 90) {
                continue;
            }
            let stage = first(r, &["stage", "name"]);
            let stage = if stage.is_null() {
                json!("Round")
            } else {
                stage.clone()
            };
            let rid = if r["id"].is_null() {
                js::string(&r["announcedOn"])
            } else {
                js::string(&r["id"])
            };
            if signals::add_signal(
                db,
                company,
                signals::NewSignal {
                    account: Some(id),
                    domain: Some(domain),
                    person: None,
                    kind: "funding",
                    at: at_of(&r["announcedOn"]),
                    source: "enrich",
                    detail: json!({ "stage": stage, "amount": r["moneyRaised"] }),
                    dedupe_key: format!("funding:{id}:{rid}"),
                },
                true,
            )
            .await?
            .is_some()
            {
                sigs += 1;
            }
        }
        let news = read(
            "treg.companies.news",
            json!({ "domain": domain, "limit": 5 }),
            false,
        )
        .await;
        let arts = news
            .pointer("/output/articles")
            .or_else(|| news.get("articles"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for n in arts.iter().take(5) {
            let at = first(n, &["published_at", "date", "found_at", "publishedAt"]);
            let t = first(n, &["title", "summary"]);
            let title = if t.is_null() {
                String::new()
            } else {
                js::slice(&js::string(t), 200)
            };
            if title.is_empty() || !recent(at, 30) {
                continue;
            }
            let key = if n["url"].is_null() {
                title.clone()
            } else {
                js::string(&n["url"])
            };
            if signals::add_signal(
                db,
                company,
                signals::NewSignal {
                    account: Some(id),
                    domain: Some(domain),
                    person: None,
                    kind: "news",
                    at: at_of(at),
                    source: "enrich",
                    detail: json!({ "title": title, "url": n["url"] }),
                    dedupe_key: format!("news:{id}:{key}"),
                },
                true,
            )
            .await?
            .is_some()
            {
                sigs += 1;
            }
        }
        if ok > 0 {
            ledger::settle(db, &h, usd, None, None, None, c.credits).await?;
            sqlx::query("update abm_accounts set enriched_at = now() where id = $1")
                .bind(id)
                .execute(db)
                .await?;
        } else {
            ledger::refund(db, &h).await?;
        }
        done += 1;
    }
    let checks = champion_moves(c, company, user).await?;
    if sigs > 0 || checks > 0 {
        signals::after_signals(db, company, None).await?;
    }
    Ok(json!({ "accounts": done, "signals": sigs, "checks": checks }))
}

/// Past champions with a LinkedIn profile: did they change jobs? At most 20 checks a week, each person once a month.
async fn champion_moves(c: &Ctx, company: &str, user: &str) -> Result<usize> {
    let db = &c.db;
    let recs = crate::plays::audiences::list_records(
        db,
        company,
        "person",
        &[json!({ "field": "customer", "op": "is", "value": "yes" })],
        500,
    )
    .await
    .map(|r| r.rows)
    .unwrap_or_default();
    let mut people: Vec<(String, String, String, Value)> = recs
        .iter()
        .map(|r| {
            let name = if r["name"].is_null() {
                if r["attrs"]["full_name"].is_null() {
                    String::new()
                } else {
                    js::string(&r["attrs"]["full_name"])
                }
            } else {
                js::string(&r["name"])
            };
            let li = if js::truthy(&r["attrs"]["linkedin"]) {
                js::string(&r["attrs"]["linkedin"])
            } else {
                String::new()
            };
            (
                name,
                li,
                norm_domain(&r["attrs"]["domain"]),
                r["attrs"]["email"].clone(),
            )
        })
        .collect();
    let extra: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as("select name, linkedin, (select domain from abm_accounts a where a.id = p.account_id) from abm_people p where company_id = $1 and past_champion and linkedin is not null")
        .bind(company).fetch_all(db).await?;
    for (n, l, d) in extra {
        people.push((n, l.unwrap_or_default(), d.unwrap_or_default(), Value::Null));
    }
    let month = chrono::Utc::now().format("%Y-%m").to_string();
    let mut seen: Vec<String> = vec![];
    let mut checks = 0;
    for (name, li, domain, email) in people
        .into_iter()
        .filter(|p| !p.0.is_empty() && !p.1.is_empty() && !p.2.is_empty())
    {
        if checks >= MAX_JOB_CHECKS || seen.contains(&li) {
            continue;
        }
        seen.push(li.clone());
        let reference = format!("job:{li}:{month}");
        let already: Option<i32> = sqlx::query_scalar("select 1 from ledger where company_id::text = $1 and action_key = 'abm.job_change' and ref = $2 and status <> 'refunded' limit 1")
            .bind(company).bind(&reference).fetch_optional(db).await.unwrap_or(None);
        if already.is_some() {
            continue;
        }
        let h = hold(c, company, user, "abm.job_change", &reference).await?;
        checks += 1;
        let Some(p) = &c.providers else {
            ledger::refund(db, &h).await?;
            continue;
        };
        let mut o = gtm_providers::CallOptions::new(company, format!("abm-job:{li}:{month}"));
        o.max_cost_usd = Some(0.08);
        let mut attempts = gtm_providers::Attempts::default();
        let r = p
            .call(
                "leadmagic.x.job-change-detector",
                &json!({ "profile_url": li, "company_domain": domain }),
                &o,
                &mut attempts,
                now_ms(),
            )
            .await;
        let r = match r {
            Ok(r) if r.status < 400 && !r.treg_error => r,
            _ => {
                ledger::refund(db, &h).await?;
                continue;
            }
        };
        ledger::settle(db, &h, r.cost_usd, None, None, None, c.credits).await?;
        let b = &r.body;
        if !js::truthy(&b["job_change_detected"]) {
            continue;
        }
        let comp = first(b, &["current_company"]);
        let comp = if comp.is_null() {
            &b["current_position"]["company"]
        } else {
            comp
        };
        let company_name = if comp.is_null() {
            String::new()
        } else {
            js::string(comp)
        };
        let nd = first(b, &["current_company_domain"]);
        let nd = if !nd.is_null() {
            nd.clone()
        } else if !b["current_position"]["company_domain"].is_null() {
            b["current_position"]["company_domain"].clone()
        } else {
            b["current_position"]["company_website"].clone()
        };
        let new_domain = norm_domain(&nd);
        let acc: Option<String> = if new_domain.is_empty() {
            None
        } else {
            sqlx::query_scalar("select id from abm_accounts where company_id = $1 and domain = $2 and excluded is distinct from 'removed'")
                .bind(company).bind(&new_domain).fetch_optional(db).await?
        };
        let title = &b["current_position"]["title"];
        signals::add_signal(db, company, signals::NewSignal {
            account: acc.as_deref(), domain: (!new_domain.is_empty()).then_some(new_domain.as_str()), person: None, kind: "job_change", at: None, source: "enrich",
            detail: json!({ "name": name, "email": email, "linkedin": li, "from": domain, "to": company_name,
                "toDomain": if new_domain.is_empty() { Value::Null } else { json!(new_domain) }, "title": if title.is_null() { json!("") } else { title.clone() } }),
            dedupe_key: format!("job:{li}:{}", company_name.to_lowercase()),
        }, true).await?;
    }
    Ok(checks)
}

/// The weekly task: every ABM company.
pub async fn refresh_all(c: &Ctx) -> Result<usize> {
    let cos = super::programs::abm_companies(&c.db).await?;
    for co in &cos {
        if let Err(e) = refresh_company(c, co, None, false).await {
            eprintln!("abm refresh {co}: {e}");
        }
    }
    Ok(cos.len())
}
