//! Accounts that fit (the app's `abm-flow/fits.ts`): companies matching each ICP of the plan, each judged for
//! fit against that ICP. Runs on the worker only when the person asked (`sync.fitsAsked`, after seeing the price);
//! saving the ICP no longer searches on its own. New rows are added, nothing removed; a company found by two ICPs is
//! one row with both labels; nothing is picked for the person. A failed search shows its reason; they can ask again.
use super::js::{arr, ensure_arr, iso, num, s, st, stringify, truthy};
use super::outside::Outside;
use super::store::{load, mutate};
use crate::abm_linkedin::R;
use serde_json::{Value, json};
use sqlx::PgPool;

/// The ICP's key (Node `icpKey`): a change to any of these looks again.
pub fn icp_key(i: &Value) -> String {
    let or_arr = |v: &Value| if v.is_null() { json!([]) } else { v.clone() };
    let k = json!([
        or_arr(&i["industries"]),
        i["employees_min"],
        i["employees_max"],
        or_arr(&i["countries"]),
        or_arr(&i["never"])
    ]);
    gtm_engine::registry::h(&stringify(&k)).to_string()
}
fn question(i: &Value) -> String {
    let inds: Vec<String> = arr(&i["industries"]).iter().map(s).collect();
    let size = if i["employees_min"].is_null() {
        String::new()
    } else {
        let max = i["employees_max"].as_f64().unwrap_or(100_000.0);
        format!(
            " with {} to {} employees",
            s(&i["employees_min"]),
            if max >= 100_000.0 {
                "any number of".to_owned()
            } else {
                s(&i["employees_max"])
            }
        )
    };
    let countries: Vec<String> = arr(&i["countries"]).iter().map(s).collect();
    let never: Vec<String> = arr(&i["never"]).iter().map(s).collect();
    format!(
        "Is {{{{company}}}} a {} company{size}{}{}?",
        if inds.is_empty() {
            "good-fit".to_owned()
        } else {
            inds.join(" or ")
        },
        if countries.is_empty() {
            String::new()
        } else {
            format!(" in {}", countries.join(", "))
        },
        if never.is_empty() {
            String::new()
        } else {
            format!(", and not one of: {}", never.join(", "))
        }
    )
}
fn capital(x: &str) -> String {
    let mut c = x.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}
fn log(d: &mut Value, at: &str, ok: bool, text: String) {
    let l = ensure_arr(&mut d["sync"], "log");
    l.insert(
        0,
        json!({ "at": at, "tool": "research", "ok": ok, "text": text }),
    );
    l.truncate(30);
}

/// The key of one ICP row as searched (`id:icpKey`), so `sync.fitsFor` says which ICPs were searched with what.
fn key_of(r: &Value) -> String {
    format!("{}:{}", s(&r["id"]), icp_key(&r["fields"]))
}

struct Added {
    row: Value,
    icps: Vec<String>,
}

/// Find and judge companies that fit the ICPs the person asked for (`sync.fitsAsked`; none named = every ICP of the
/// plan). Returns how many rows were found.
pub async fn find_fits(db: &PgPool, out: &dyn Outside, company: &str, now: f64) -> R<usize> {
    let (doc, version) = load(db, company).await?;
    let asked = doc["sync"]["fitsAsked"].clone();
    if version == 0 || !truthy(&asked) {
        return Ok(0);
    }
    let any = |f: &Value| {
        !arr(&f["industries"]).is_empty()
            || !arr(&f["countries"]).is_empty()
            || truthy(&f["employees_min"])
            || truthy(&f["employees_max"])
    };
    let icps: Vec<Value> = out
        .icps(company, &doc)
        .await
        .into_iter()
        .filter(|r| any(&r["fields"]))
        .collect();
    let want: Vec<String> = arr(&asked["icps"]).iter().map(s).collect();
    let todo: Vec<Value> = icps
        .into_iter()
        .filter(|r| want.is_empty() || want.contains(&s(&r["id"])))
        .collect();
    if todo.is_empty() {
        mutate(db, company, |d| {
            if let Some(m) = d["sync"].as_object_mut() {
                m.remove("fitsAsked");
            }
        })
        .await?;
        return Ok(0);
    }
    let mut parts: Vec<String> = st(&doc["sync"]["fitsFor"])
        .split('|')
        .filter(|k| {
            !k.is_empty()
                && !todo
                    .iter()
                    .any(|r| k.starts_with(&format!("{}:", s(&r["id"]))))
        })
        .map(str::to_owned)
        .collect();
    parts.extend(todo.iter().map(key_of));
    let key = parts.join("|");

    let have: Vec<String> = arr(&doc["finds"]).iter().map(|f| s(&f["domain"])).collect();
    let mut added: Vec<Added> = vec![];
    let mut relabel: Vec<(String, Vec<String>)> = vec![];
    let mut err = String::new();
    'icps: for r in &todo {
        let (icp_id, icp) = (s(&r["id"]), &r["fields"]);
        // The app also checks the wallet here ("Not enough in your wallet"); the Rust ledger has no balance check.
        let rows = match out.search(company, icp).await {
            Err(e) => {
                err = e.chars().take(140).collect();
                break 'icps;
            }
            Ok((rows, usd)) => {
                if usd > 0.0 {
                    out.charge(company, usd, "search").await;
                }
                rows
            }
        };
        let never: Vec<String> = arr(&icp["never"])
            .iter()
            .map(|n| s(n).to_lowercase())
            .collect();
        let mut ok: Vec<Value> = vec![];
        for r in rows {
            let d = s(&r["domain"]);
            let name = s(&r["company"]).to_lowercase();
            if d.is_empty() || ok.iter().any(|x| st(&x["domain"]) == d) {
                continue;
            }
            if never
                .iter()
                .any(|n| !n.is_empty() && (name.contains(n.as_str()) || d.contains(n.as_str())))
            {
                continue;
            }
            ok.push(r);
        }
        // Already suggested (earlier, or by another ICP's search): one row, one more label. Judged again only when new.
        for r in ok.iter().filter(|r| have.contains(&s(&r["domain"]))) {
            let d = s(&r["domain"]);
            match relabel.iter_mut().find(|(x, _)| *x == d) {
                Some((_, ids)) => ids.push(icp_id.clone()),
                None => relabel.push((d, vec![icp_id.clone()])),
            }
        }
        let q = question(icp);
        for r0 in ok.into_iter().filter(|r| !have.contains(&s(&r["domain"]))) {
            let prev = added
                .iter()
                .position(|a| st(&a.row["domain"]) == st(&r0["domain"]));
            let (r, usd) = match prev {
                Some(i) => {
                    let mut r = r0.clone();
                    r["employees"] = added[i].row["employees"].clone();
                    r["industry"] = added[i].row["industry"].clone();
                    (r, 0.0)
                }
                None => out.facts(company, r0).await,
            };
            if usd > 0.0 {
                out.charge(company, usd, "enrich").await;
            }
            let name = s(&r["company"]);
            let mut ctx = json!({ "company": name, "domain": r["domain"],
                "employees": if r["employees"].is_null() { json!("unknown") } else { r["employees"].clone() },
                "industry": if truthy(&r["industry"]) { r["industry"].clone() } else { json!("unknown") } });
            if truthy(&r["about"]) {
                ctx["about"] = r["about"].clone();
            }
            let (mut fit, mut why) = (0.5, "Couldn't judge fit".to_owned());
            match out
                .judge(company, &q.replace("{{company}}", &name), ctx)
                .await
            {
                Ok((p, reason, usd)) => {
                    if usd > 0.0 {
                        out.charge(company, usd, "judge").await;
                    }
                    fit = p;
                    why = reason;
                }
                Err(e) => eprintln!("abm fits judge {company} {e}"),
            }
            if let Some(i) = prev {
                let a = &mut added[i];
                a.icps.push(icp_id.clone());
                if fit > a.row["fit"].as_f64().unwrap_or(0.0) {
                    a.row["fit"] = json!(fit);
                    a.row["why"] = json!(why);
                }
                continue;
            }
            let ind = if truthy(&r["industry"]) {
                capital(&s(&r["industry"]))
            } else {
                String::new()
            };
            let emp = r["employees"]
                .as_f64()
                .or_else(|| s(&r["employees"]).parse().ok())
                .unwrap_or(0.0);
            added.push(Added {
                row: json!({ "id": format!("fit-{}", s(&r["domain"])), "name": name, "domain": r["domain"], "employees": emp,
                    "industry": ind, "fit": fit, "why": why }),
                icps: vec![icp_id.clone()],
            });
        }
    }
    if !err.is_empty() {
        added.clear();
        relabel.clear();
    }

    let at = iso(now);
    let n = added.len();
    mutate(db, company, |d| {
        if !d["sync"].is_object() {
            d["sync"] = json!({ "log": [] });
        }
        d["sync"]["fitsAt"] = json!(at);
        d["sync"]["fitsTried"] = json!(key);
        if let Some(m) = d["sync"].as_object_mut() {
            m.remove("fitsAsked");
        }
        if !err.is_empty() {
            d["sync"]["fitsErr"] = json!(err);
            log(
                d,
                &at,
                false,
                format!("Accounts that fit: couldn't search ({err})"),
            );
            return;
        }
        if let Some(m) = d["sync"].as_object_mut() {
            m.remove("fitsErr");
        }
        d["sync"]["fitsFor"] = json!(key);
        for (domain, ids) in &relabel {
            if let Some(f) = d["finds"]
                .as_array_mut()
                .and_then(|x| x.iter_mut().find(|f| st(&f["domain"]) == domain))
            {
                let mut all: Vec<String> = arr(&f["icps"]).iter().map(s).collect();
                for id in ids {
                    if !all.contains(id) {
                        all.push(id.clone());
                    }
                }
                f["icps"] = json!(all);
            }
        }
        let have: Vec<String> = arr(&d["finds"]).iter().map(|f| s(&f["domain"])).collect();
        let rows: Vec<&Added> = added
            .iter()
            .filter(|a| !have.contains(&s(&a.row["domain"])))
            .collect();
        let finds = ensure_arr(d, "finds");
        for a in &rows {
            let mut f = a.row.clone();
            f["icps"] = json!(a.icps);
            f["signal"] = json!("–");
            f["tab"] = json!("fit");
            finds.push(f);
        }
        // Nothing is picked for the person; strong fits sort first.
        let keep = rows
            .iter()
            .filter(|a| a.row["fit"].as_f64().unwrap_or(0.0) >= 0.6)
            .count();
        let per = if todo.len() > 1 {
            format!(
                " ({})",
                todo.iter()
                    .map(|r| format!(
                        "{}: {}",
                        s(&r["name"]),
                        rows.iter()
                            .filter(|a| a.icps.contains(&s(&r["id"])))
                            .count()
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else {
            String::new()
        };
        log(
            d,
            &at,
            true,
            format!(
                "Accounts that fit: {} found{per}, {keep} fit",
                num(rows.len() as f64)
            ),
        );
    })
    .await?;
    Ok(if err.is_empty() { n } else { 0 })
}
