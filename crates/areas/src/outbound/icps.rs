//! Several ICPs, an ICP from closed-won deals, and market segments (Node `outbound/icps.ts`). The first active ICP is
//! mirrored to Settings so every play keeps reading it. Deals come from a CSV. Segment counts need the data connection
//! (mock data counts).

use super::settings::{get_settings, norm_keys, save_icp, save_setup};
use super::{Result, is_mock, n, s, say, writer_mock};
use crate::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::collections::HashSet;

const EXTRA: [&str; 6] = [
    "team_rule",
    "decision_makers",
    "reporting_line",
    "tech",
    "pains",
    "signals",
];

/// What they sell, from onboarding: the first three offerings, else the one-line pitch (Node `offerOf`).
pub fn offer_of(ctx: &Value) -> String {
    let offerings: Vec<String> = ctx["offerings"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|o| match o {
                    Value::String(x) => x.clone(),
                    _ => o["name"].as_str().unwrap_or("").to_owned(),
                })
                .map(|o| js::trim(&o).to_owned())
                .filter(|o| !o.is_empty())
                .collect()
        })
        .unwrap_or_default();
    if !offerings.is_empty() {
        return offerings.into_iter().take(3).collect::<Vec<_>>().join(", ");
    }
    ctx["pitch"]
        .as_str()
        .map(|p| js::trim(p).to_owned())
        .unwrap_or_default()
}

/// Onboarding's "Who you sell to" (+ what you sell, main market) as ICPs (Node `icpsFromOnboarding`): (name, fields).
/// Empty when onboarding left it empty.
pub fn icps_from_onboarding(ctx: &Value) -> Vec<(String, Value)> {
    let buyers = ctx["buyers"]
        .as_str()
        .map(|b| js::trim(b).split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_default();
    if buyers.is_empty() {
        return vec![];
    }
    let offer = offer_of(ctx);
    let country = ctx["country"].as_str().unwrap_or("");
    super::icp_split::split_icps(&buyers, country)
        .into_iter()
        .map(|d| {
            (
                s(&d["name"]),
                Value::Object(super::icp_pick::fields_from_draft(&d, Some(&offer))),
            )
        })
        .collect()
}

/// Makes sure the workspace has at least one ICP: the one from Outbound setup, else onboarding's ICP cards, else its
/// "Who you sell to" split into ICPs.
pub async fn ensure_icps(db: &PgPool, ws: &str) -> Result<()> {
    let have: i32 =
        sqlx::query_scalar("select count(*)::int from outbound_icps where workspace_id::text = $1")
            .bind(ws)
            .fetch_one(db)
            .await?;
    if have > 0 {
        return Ok(());
    }
    let icp = get_settings(db, ws).await?["icp"].clone();
    let from_setup = icp.as_object().is_some_and(|m| !m.is_empty());
    let seeds: Vec<(String, Value)> = if from_setup {
        let name = match icp["titles"].get(0).filter(|t| js::truthy(t)) {
            Some(t) => format!(
                "{}, {}",
                s(t),
                icp["industries"]
                    .get(0)
                    .map_or_else(|| "any industry".into(), s)
                    .to_lowercase()
            ),
            None => "First ICP".into(),
        };
        vec![(name, icp)]
    } else {
        let doc: Option<(Option<Value>, Option<Value>)> = sqlx::query_as(
            "select doc->'context', doc->'onboard'->'icps' from company_state where company_id = $1 and key = 'search'",
        )
        .bind(ws)
        .fetch_optional(db)
        .await
        .ok()
        .flatten();
        let (c, cards) = doc.unwrap_or((None, None));
        let c = c.unwrap_or(Value::Null);
        let a = crate::b::profile::load_a(db, ws).await;
        let c = crate::b::profile::fill(&c, &a.context());
        let offer = offer_of(&c);
        let cards = cards
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let seeds: Vec<(String, Value)> = if cards.is_empty() {
            // Set-up's ICP cards first (typed in Company profile or confirmed in the first run), else the text split.
            let from_a: Vec<(String, Value)> = crate::b::profile::icp_seeds(&a)
                .into_iter()
                .map(|(n, d)| {
                    (
                        n,
                        Value::Object(super::icp_pick::fields_from_draft(&d, Some(&offer))),
                    )
                })
                .collect();
            if from_a.is_empty() {
                icps_from_onboarding(&c)
            } else {
                from_a
            }
        } else {
            cards
                .iter()
                .filter(|c| !js::trim(&s(&c["name"])).is_empty())
                .map(|c| {
                    (
                        js::slice(js::trim(&s(&c["name"])), 80),
                        Value::Object(super::icp_pick::fields_from_draft(c, Some(&offer))),
                    )
                })
                .collect()
        };
        if seeds.is_empty() {
            return Ok(());
        }
        seeds
    };
    // Concurrent requests could both see none and both insert: lock the workspace first.
    let mut tx = db.begin().await?;
    sqlx::query("select pg_advisory_xact_lock(hashtext('icps:' || $1::text))")
        .bind(ws)
        .execute(&mut *tx)
        .await?;
    let none: Option<i32> =
        sqlx::query_scalar("select 1 from outbound_icps where workspace_id = $1::uuid limit 1")
            .bind(ws)
            .fetch_optional(&mut *tx)
            .await?;
    if none.is_none() {
        for (i, (name, fields)) in seeds.iter().enumerate() {
            sqlx::query(
                "insert into outbound_icps (workspace_id, name, fields, position) values ($1::uuid, $2, $3, $4)",
            )
            .bind(ws)
            .bind(name)
            .bind(fields)
            .bind(i as i32)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    if !from_setup {
        mirror_primary(db, ws).await?;
    }
    Ok(())
}

pub async fn list_icps(db: &PgPool, ws: &str, with_archived: bool) -> Result<Vec<Value>> {
    ensure_icps(db, ws).await?;
    Ok(sqlx::query_scalar(&format!(
        "select to_jsonb(x) from (select i.id, i.name, i.fields, i.archived, i.position,
            (select count(*)::int from outbound_segments s where s.icp_id = i.id) as segments,
            (select count(*)::int from outbound_segments s where s.icp_id = i.id and s.picked) as picked,
            coalesce((select sum(contacts)::int from outbound_segments s where s.icp_id = i.id and s.picked), 0) as contacts,
            (select count(*)::int from outbound_deals d where d.workspace_id = i.workspace_id) as deals
           from outbound_icps i where i.workspace_id::text = $1 {} order by i.archived, i.position, i.created_at) x",
        if with_archived { "" } else { "and not i.archived" }
    ))
    .bind(ws)
    .fetch_all(db)
    .await?)
}

pub(crate) async fn mirror_primary(db: &PgPool, ws: &str) -> Result<()> {
    let first: Option<Value> = sqlx::query_scalar(
        "select fields from outbound_icps where workspace_id::text = $1 and not archived order by position, created_at limit 1",
    )
    .bind(ws)
    .fetch_optional(db)
    .await?;
    if let Some(f) = first {
        let mut base = f.as_object().cloned().unwrap_or_default();
        for k in EXTRA {
            base.shift_remove(k);
        }
        save_icp(db, ws, &Value::Object(base)).await?;
    }
    Ok(())
}

fn row_json(sql_alias: &str) -> String {
    format!("to_jsonb({sql_alias})")
}

/// Save (or add) an ICP. `r` is the posted `{id?, name, fields}`.
pub async fn save_icp_row(db: &PgPool, ws: &str, r: &Value) -> Result<Value> {
    if !r.is_object() {
        return say("Cannot read properties of undefined (reading 'name')");
    }
    let name = super::st(&r["name"]);
    if name.is_empty() {
        return say("Name the ICP");
    }
    let mut f = r["fields"].as_object().cloned().unwrap_or_default();
    for k in ["decision_makers", "tech", "pains", "signals"] {
        match f.get(k).and_then(Value::as_array) {
            Some(a) => {
                let clean: Vec<Value> = a
                    .iter()
                    .map(|x| js::trim(&js::string(x)).to_owned())
                    .filter(|x| !x.is_empty())
                    .map(Value::String)
                    .collect();
                f.insert(k.into(), Value::Array(clean));
            }
            None => {
                f.shift_remove(k);
            }
        }
    }
    let f = Value::Object(f);
    let id = r["id"].as_str().filter(|x| !x.is_empty());
    let row: Value = match id {
        Some(id) => sqlx::query_scalar(&format!(
            "update outbound_icps i set name = $3, fields = $4, updated_at = now() where id::text = $1 and workspace_id::text = $2 returning {}",
            row_json("i")
        ))
        .bind(id)
        .bind(ws)
        .bind(&name)
        .bind(&f)
        .fetch_one(db)
        .await?,
        None => sqlx::query_scalar(&format!(
            "insert into outbound_icps as i (workspace_id, name, fields, position) values ($1::uuid, $2, $3, (select coalesce(max(position), -1) + 1 from outbound_icps where workspace_id = $1::uuid)) returning {}",
            row_json("i")
        ))
        .bind(ws)
        .bind(&name)
        .bind(&f)
        .fetch_one(db)
        .await?,
    };
    mirror_primary(db, ws).await?;
    Ok(row)
}

pub async fn duplicate_icp(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    let r: Value = sqlx::query_scalar(
        "select to_jsonb(i) from outbound_icps i where id::text = $1 and workspace_id::text = $2",
    )
    .bind(id)
    .bind(ws)
    .fetch_one(db)
    .await?;
    save_icp_row(
        db,
        ws,
        &json!({ "name": format!("{} (copy)", s(&r["name"])), "fields": r["fields"] }),
    )
    .await
}

pub async fn archive_icp(db: &PgPool, ws: &str, id: &str, archived: bool) -> Result<()> {
    let left: i32 = sqlx::query_scalar(
        "select count(*)::int from outbound_icps where workspace_id::text = $1 and not archived and id::text <> $2",
    )
    .bind(ws)
    .bind(id)
    .fetch_one(db)
    .await?;
    if archived && left == 0 {
        return say("Keep at least one ICP");
    }
    sqlx::query(
        "update outbound_icps set archived = $3 where id::text = $1 and workspace_id::text = $2",
    )
    .bind(id)
    .bind(ws)
    .bind(archived)
    .execute(db)
    .await?;
    mirror_primary(db, ws).await
}

// ---- company context (setup step "Company") ----------------------------------------------------------------------
pub async fn get_context(db: &PgPool, ws: &str) -> Result<Value> {
    let c = get_settings(db, ws).await?["setup"]["company"].clone();
    Ok(if c.is_null() { json!({}) } else { c })
}
pub async fn save_context(db: &PgPool, ws: &str, c: &Value) -> Result<Value> {
    let mut m = Map::new();
    m.insert("company".into(), c.clone());
    save_setup(db, ws, m).await?;
    Ok(c.clone())
}

// ---- closed-won deals → an ICP -------------------------------------------------------------------------------------
fn num(x: Option<String>) -> Option<f64> {
    let digits: String = x
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let v = if digits.is_empty() {
        0.
    } else {
        digits.parse::<f64>().unwrap_or(f64::NAN)
    };
    (v.is_finite() && v > 0.).then_some(v)
}
/// The first of `keys` present with something in it (Node `pick`: `null` reads "null").
fn pick(r: &Map<String, Value>, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| {
        r.get(*k)
            .map(|v| js::trim(&js::string(v)).to_owned())
            .filter(|v| !v.is_empty())
    })
}

/// Deals from a CSV (any common column names). Missing industry or size is filled from the domain with mock data.
pub async fn import_deals(db: &PgPool, ws: &str, rows: &[Value]) -> Result<i64> {
    let mut count = 0;
    for r0 in rows {
        let r = norm_keys(r0);
        let domain = super::settings::bare_domain(
            &pick(
                &r,
                &["domain", "website", "company_domain", "company_website"],
            )
            .unwrap_or_default(),
        );
        let domain = (!domain.is_empty()).then_some(domain);
        let company = pick(
            &r,
            &["company", "company_name", "account", "account_name", "name"],
        )
        .or_else(|| domain.clone());
        let Some(company) = company else { continue };
        let mut industry = pick(&r, &["industry", "vertical", "sector"]);
        let mut employees = num(pick(
            &r,
            &[
                "employees",
                "employee_count",
                "company_size",
                "size",
                "headcount",
            ],
        ));
        if is_mock()
            && let Some(d) = &domain
        {
            let x = gtm_engine::registry::h(d);
            industry.get_or_insert_with(|| {
                [
                    "Professional services",
                    "Software",
                    "Healthcare",
                    "Financial services",
                ][(x % 4) as usize]
                    .into()
            });
            employees.get_or_insert([25., 60., 120., 240., 600.][(x % 5) as usize]);
        }
        sqlx::query(
            "insert into outbound_deals (workspace_id, company, domain, industry, employees, country, amount, title, won_at, data)
             values ($1::uuid,$2,$3,$4,$5,$6,$7,$8,$9::date,$10)",
        )
        .bind(ws)
        .bind(&company)
        .bind(&domain)
        .bind(&industry)
        .bind(employees)
        .bind(pick(&r, &["country", "region"]))
        .bind(num(pick(&r, &["amount", "deal_value", "value", "arr", "acv"])))
        .bind(pick(&r, &["title", "buyer_title", "contact_title", "champion_title"]))
        .bind(pick(&r, &["won", "won_at", "close_date", "closed_at"]))
        .bind(r0)
        .execute(db)
        .await?;
        count += 1;
    }
    Ok(count)
}

/// The pattern in the customer's won deals, and the ICP it suggests. Counted in code; the AI writes the summary.
pub async fn deal_pattern(db: &PgPool, ws: &str) -> Result<Value> {
    let d: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('industry', industry, 'employees', employees, 'country', country, 'amount', amount::float8, 'title', title)
           from outbound_deals where workspace_id::text = $1",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    if d.is_empty() {
        return Ok(Value::Null);
    }
    let len = d.len() as f64;
    let top = |key: &str| -> Vec<(String, f64)> {
        let mut c: Vec<(String, usize)> = vec![];
        for x in &d {
            if let Some(v) = x[key].as_str().filter(|v| !v.is_empty()) {
                match c.iter_mut().find(|(k, _)| k == v) {
                    Some(e) => e.1 += 1,
                    None => c.push((v.to_owned(), 1)),
                }
            }
        }
        c.sort_by_key(|a| std::cmp::Reverse(a.1));
        c.into_iter()
            .take(4)
            .map(|(name, k)| (name, k as f64 / len))
            .collect()
    };
    let mut emp: Vec<f64> = d
        .iter()
        .filter_map(|x| x["employees"].as_f64())
        .filter(|x| *x > 0.)
        .collect();
    emp.sort_by(f64::total_cmp);
    let size = (!emp.is_empty()).then(|| {
        let l = emp.len();
        (
            emp[(l as f64 * 0.2).floor() as usize],
            emp[(l - 1).min((l as f64 * 0.8).floor() as usize)],
        )
    });
    let amounts: Vec<f64> = d
        .iter()
        .filter_map(|x| x["amount"].as_f64())
        .filter(|x| *x > 0.)
        .collect();
    let (industries, countries, titles) = (top("industry"), top("country"), top("title"));
    let amount = (!amounts.is_empty())
        .then(|| js::round(amounts.iter().sum::<f64>() / amounts.len() as f64));
    let main: Vec<&(String, f64)> = industries.iter().filter(|x| x.1 >= 0.2).collect();
    let pick_names = |xs: &[(String, f64)], min: f64| -> Vec<String> {
        xs.iter()
            .filter(|x| x.1 >= min)
            .map(|x| x.0.clone())
            .collect()
    };
    let mut proposal = Map::new();
    proposal.insert(
        "industries".into(),
        json!(if main.is_empty() {
            industries.iter().take(1).map(|x| x.0.clone()).collect()
        } else {
            main.iter().map(|x| x.0.clone()).collect::<Vec<_>>()
        }),
    );
    if let Some((lo, hi)) = size {
        proposal.insert("employees_min".into(), n(lo));
        proposal.insert("employees_max".into(), n(hi));
    }
    proposal.insert("countries".into(), json!(pick_names(&countries, 0.15)));
    proposal.insert("titles".into(), json!(pick_names(&titles, 0.15)));
    let mut summary = format!(
        "{} won deals. {}{}{}{}.",
        d.len(),
        industries.first().map_or(String::new(), |i| format!(
            "{}% are {}",
            js::round(i.1 * 100.),
            i.0.to_lowercase()
        )),
        size.map_or(String::new(), |(a, b)| format!(
            ", most with {}–{} people",
            js::num_str(a),
            js::num_str(b)
        )),
        titles.first().map_or(String::new(), |t| format!(
            "; the buyer is usually the {}",
            t.0
        )),
        amount.map_or(String::new(), |a| format!(
            "; average deal ${}",
            super::fmt(a)
        )),
    );
    let shares = |xs: &[(String, f64)]| -> Value {
        Value::Array(
            xs.iter()
                .map(|(name, share)| json!({ "name": name, "share": n(*share) }))
                .collect(),
        )
    };
    let size_v = size.map_or(Value::Null, |(a, b)| json!({ "min": n(a), "max": n(b) }));
    let amount_v = amount.map_or(Value::Null, n);
    if !writer_mock()
        && let Ok(out) = super::write_or_extract(
                "In two plain sentences, describe the pattern in these closed-won deals and who to target next. Only use the numbers given.",
                None,
                &json!({ "deals": d.len(), "industries": shares(&industries), "size": size_v, "countries": shares(&countries), "titles": shares(&titles), "average_deal": amount_v }),
        )
        .await
        && !out["text"].is_null()
    {
        summary = s(&out["text"]);
    }
    Ok(json!({
        "deals": d.len(), "industries": shares(&industries), "size": size_v, "countries": shares(&countries),
        "titles": shares(&titles), "amount": amount_v, "summary": summary, "proposal": proposal,
    }))
}

// ---- segments ------------------------------------------------------------------------------------------------------
const SIZE_BANDS: [(&str, f64, f64); 3] = [
    ("11–50", 11., 50.),
    ("51–200", 51., 200.),
    ("201–1,000", 201., 1000.),
];

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(s).collect())
        .unwrap_or_default()
}

/// 5–10 segments for an ICP: industry × size band (× country when it has several). Replaces unpicked suggestions.
pub async fn suggest_segments(db: &PgPool, ws: &str, icp_id: &str) -> Result<Value> {
    let fields: Value = sqlx::query_scalar(
        "select fields from outbound_icps where id::text = $1 and workspace_id::text = $2",
    )
    .bind(icp_id)
    .bind(ws)
    .fetch_one(db)
    .await?;
    let ind = strs(&fields["industries"]);
    let industries: Vec<String> = if ind.is_empty() {
        vec!["Software".into()]
    } else {
        ind
    }
    .into_iter()
    .take(4)
    .collect();
    let lo = fields["employees_min"].as_f64().unwrap_or(11.);
    let hi = fields["employees_max"].as_f64().unwrap_or(1000.);
    let bands: Vec<_> = SIZE_BANDS
        .iter()
        .filter(|(_, a, b)| *b >= lo && *a <= hi)
        .collect();
    let bands = if bands.is_empty() {
        vec![&SIZE_BANDS[1]]
    } else {
        bands
    };
    let cs = strs(&fields["countries"]);
    let countries: Vec<String> = if cs.is_empty() {
        vec!["United States".into()]
    } else {
        cs
    }
    .into_iter()
    .take(2)
    .collect();
    let titles = if fields["titles"].is_null() {
        json!([])
    } else {
        fields["titles"].clone()
    };
    let mut combos = vec![];
    for i in &industries {
        for (label, a, b) in &bands {
            let cl: Vec<&String> = if countries.len() > 1 {
                countries.iter().collect()
            } else {
                vec![&countries[0]]
            };
            for c in cl {
                let name = format!(
                    "{i}, {label} people{}",
                    if countries.len() > 1 {
                        format!(", {c}")
                    } else {
                        String::new()
                    }
                );
                combos.push((name, json!({ "industry": i, "employees_min": n(*a), "employees_max": n(*b), "country": c, "titles": titles })));
            }
        }
    }
    let picked: HashSet<String> =
        sqlx::query_scalar("select name from outbound_segments where icp_id::text = $1 and picked")
            .bind(icp_id)
            .fetch_all(db)
            .await?
            .into_iter()
            .collect();
    sqlx::query("delete from outbound_segments where icp_id::text = $1 and not picked")
        .bind(icp_id)
        .execute(db)
        .await?;
    let mut pos = 0;
    for (name, filters) in combos.into_iter().take(10) {
        if picked.contains(&name) {
            continue;
        }
        let c = count_segment(&filters);
        sqlx::query(
            "insert into outbound_segments (workspace_id, icp_id, name, filters, why, companies, contacts, counted_at, position)
             values ($1::uuid,$2::uuid,$3,$4,null,$5,$6,case when $7 then now() end,$8)",
        )
        .bind(ws)
        .bind(icp_id)
        .bind(&name)
        .bind(&filters)
        .bind(c.map(|x| x.0))
        .bind(c.map(|x| x.1))
        .bind(c.is_some())
        .bind(pos)
        .execute(db)
        .await?;
        pos += 1;
    }
    list_segments(db, ws, icp_id).await
}

/// Companies and contacts in a segment. Mock data: a steady made-up count. Otherwise needs the data connection.
pub fn count_segment(f: &Value) -> Option<(i64, i64)> {
    if !is_mock() {
        return None;
    }
    let x = gtm_engine::registry::h(&f.to_string()) as f64;
    let base = match f["industry"].as_str().unwrap_or("") {
        "Software" => 9000.,
        "Professional services" => 14000.,
        "Healthcare" => 7000.,
        "Financial services" => 5000.,
        "Ecommerce" => 11000.,
        "Manufacturing" => 8000.,
        _ => 6000.,
    };
    let max = js::to_number(&f["employees_max"]);
    let size = if max <= 50. {
        1.
    } else if max <= 200. {
        0.45
    } else {
        0.18
    };
    let companies = js::round(base * size * (0.7 + (x % 60.) / 100.));
    let titles = f["titles"].as_array().map_or(1, Vec::len).max(1) as f64;
    Some((companies as i64, js::round(companies * titles * 1.3) as i64))
}

pub async fn list_segments(db: &PgPool, ws: &str, icp_id: &str) -> Result<Value> {
    let rows: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(x) from (select id, name, filters, why, companies, contacts, counted_at, picked, position from outbound_segments
          where workspace_id::text = $1 and icp_id::text = $2 order by picked desc, contacts desc nulls last, position) x",
    )
    .bind(ws)
    .bind(icp_id)
    .fetch_all(db)
    .await?;
    let picked: Vec<&Value> = rows.iter().filter(|r| r["picked"] == true).collect();
    let contacts: i64 = picked.iter().filter_map(|r| r["contacts"].as_i64()).sum();
    Ok(json!({
        "picked": picked.len(),
        "contacts": contacts,
        "per_day_quarter": if contacts > 0 { (contacts as f64 / 63.).ceil() as i64 } else { 0 },
        "counted": rows.iter().any(|r| !r["companies"].is_null()),
        "segments": rows,
    }))
    .map(|mut v: Value| {
        // Node's key order: segments first.
        let o = v.as_object_mut().expect("obj");
        let segs = o.shift_remove("segments").unwrap_or_default();
        let mut out = Map::new();
        out.insert("segments".into(), segs);
        out.extend(std::mem::take(o));
        Value::Object(out)
    })
}

pub async fn pick_segment(db: &PgPool, ws: &str, id: &str, picked: bool) -> Result<()> {
    sqlx::query(
        "update outbound_segments set picked = $3 where id::text = $1 and workspace_id::text = $2",
    )
    .bind(id)
    .bind(ws)
    .bind(picked)
    .execute(db)
    .await?;
    Ok(())
}
