//! `lib/lp-results.ts`: results per version of a landing page (lift against each version's own holdout, a
//! two-proportion z-test, "Too early" below the minimum sample). Pure.
use crate::lp::js;
use serde_json::{Map, Value, json};

pub const RANGES: [i64; 3] = [7, 30, 90];
pub const MIN_VISITORS: f64 = 100.;
pub const MIN_FILLS: f64 = 10.;
pub const SURE: f64 = 95.;
pub const LEAN: f64 = 80.;
pub const BASE_META: (&str, &str, &str, &str) = ("base", "Base", "B", "#8a8a99");
pub const COMPANY_META: (&str, &str, &str) = ("Company pages", "C", "#7c3aed");

/// Standard normal CDF (Abramowitz & Stegun 7.1.26).
pub fn norm_cdf(z: f64) -> f64 {
    let x = z.abs() / std::f64::consts::SQRT_2;
    let t = 1. / (1. + 0.3275911 * x);
    let erf = 1.
        - ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * (-x * x).exp();
    if z >= 0. {
        (1. + erf) / 2.
    } else {
        (1. - erf) / 2.
    }
}
/// Two-proportion z-test (pooled), two-sided: `{ p1, p2, diff, rel, z, p, confidence }`.
pub fn two_proportion(c1: f64, n1: f64, c2: f64, n2: f64) -> Value {
    let p1 = if n1 != 0. { c1 / n1 } else { 0. };
    let p2 = if n2 != 0. { c2 / n2 } else { 0. };
    let diff = p1 - p2;
    let pool = if n1 + n2 != 0. {
        (c1 + c2) / (n1 + n2)
    } else {
        0.
    };
    let se = (pool
        * (1. - pool)
        * ((if n1 != 0. { 1. / n1 } else { 0. }) + (if n2 != 0. { 1. / n2 } else { 0. })))
    .sqrt();
    let z = if se > 0. { diff / se } else { 0. };
    let p = if se > 0. {
        2. * (1. - norm_cdf(z.abs()))
    } else {
        1.
    };
    json!({ "p1": js::n(p1), "p2": js::n(p2), "diff": js::n(diff), "rel": if p2 > 0. { js::n(diff / p2) } else { Value::Null }, "z": js::n(z), "p": js::n(p),
        "confidence": js::n(((1. - p) * 100.).clamp(0., 100.)) })
}
fn pct(x: f64) -> String {
    format!("{}%", js::to_fixed(x * 100., 1))
}
fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.)
}
/// The verdict for a version (`treat`: `{ visitors, fills }`) against its control (the holdout).
pub fn verdict(treat: &Value, control: &Value) -> Value {
    let (tv, tf, cv, cf) = (
        f(treat, "visitors"),
        f(treat, "fills"),
        f(control, "visitors"),
        f(control, "fills"),
    );
    let mut short: Vec<String> = Vec::new();
    if tv < MIN_VISITORS {
        short.push(format!(
            "{} more visitors on the version",
            js::num(MIN_VISITORS - tv)
        ));
    }
    if cv < MIN_VISITORS {
        short.push(format!(
            "{} more held-out visitors",
            js::num(MIN_VISITORS - cv)
        ));
    }
    if tf + cf < MIN_FILLS {
        short.push(format!("{} more form fills", js::num(MIN_FILLS - tf - cf)));
    }
    let base = |m: &mut Map<String, Value>| {
        m.insert("version".into(), treat.clone());
        m.insert("control".into(), control.clone());
    };
    let mut m = Map::new();
    base(&mut m);
    if !short.is_empty() {
        for (k, v) in [
            ("label", json!("Too early")),
            ("tone", json!("mute")),
            ("pts", Value::Null),
            ("rel", Value::Null),
            ("confidence", Value::Null),
            ("incremental", Value::Null),
            ("sure", json!(false)),
            (
                "why",
                json!(format!(
                    "Needs 100 visitors on each side and 10 form fills before calling it. Still needs {}.",
                    short.join(", ")
                )),
            ),
        ] {
            m.insert(k.into(), v);
        }
        return Value::Object(m);
    }
    let t = two_proportion(tf, tv, cf, cv);
    let tc = f(&t, "confidence");
    let conf = js::round(tc).min(99.);
    let diff = f(&t, "diff");
    let up = diff > 0.;
    let sure = tc >= SURE && diff != 0.;
    let label = if sure {
        if up { "Likely real" } else { "Likely worse" }
    } else if tc >= LEAN && diff != 0. {
        if up {
            "Leaning better"
        } else {
            "Leaning worse"
        }
    } else {
        "No clear difference"
    };
    let tone = if sure {
        if up { "good" } else { "bad" }
    } else if label.starts_with("Leaning") {
        "warn"
    } else {
        "mute"
    };
    let p2 = f(&t, "p2");
    for (k, v) in [
        ("label", json!(label)),
        ("tone", json!(tone)),
        ("pts", js::n(diff * 100.)),
        ("rel", t["rel"].clone()),
        ("confidence", js::n(conf)),
        ("sure", json!(sure)),
        ("incremental", js::n(js::round(tf - tv * p2))),
        (
            "why",
            json!(format!(
                "{} of {} visitors vs {} of {} held out on the base page · {}% confidence (two-proportion test)",
                pct(f(&t, "p1")),
                js::locale(tv),
                pct(p2),
                js::locale(cv),
                js::num(conf)
            )),
        ),
    ] {
        m.insert(k.into(), v);
    }
    Value::Object(m)
}

fn rate(fl: f64, v: f64) -> Value {
    if v > 0. { js::n(fl / v) } else { Value::Null }
}
#[derive(Clone, Copy, Default)]
struct Sum {
    visitors: f64,
    views: f64,
    fills: f64,
}
impl Sum {
    fn val(self) -> Value {
        json!({ "visitors": js::n(self.visitors), "views": js::n(self.views), "fills": js::n(self.fills) })
    }
}
fn ext(m: &mut Map<String, Value>, v: Value) {
    if let Value::Object(o) = v {
        for (k, x) in o {
            m.insert(k, x);
        }
    }
}
/// Build the screen's data. `i` = `{ range, holdout, versions, rows, totalVisitors, companies, accounts, deals? }`;
/// `now_ms` = TS `i.now ?? new Date()`.
pub fn build_results(i: &Value, now_ms: i64) -> Value {
    let range = f(i, "range");
    let from = now_ms - (range * 86_400_000.) as i64;
    let rows_in = i["rows"].as_array().cloned().unwrap_or_default();
    let sum = |pred: &dyn Fn(&Value) -> bool| {
        rows_in
            .iter()
            .filter(|r| pred(r))
            .fold(Sum::default(), |a, r| Sum {
                visitors: a.visitors + f(r, "visitors"),
                views: a.views + f(r, "views"),
                fills: a.fills + f(r, "fills"),
            })
    };
    let vid = |r: &Value| js::s(&r["version_id"]);
    let is_version = |id: &str| id != "base" && !id.starts_with("company:");
    let versions = i["versions"].as_array().cloned().unwrap_or_default();
    let known: Vec<String> = versions.iter().map(|v| js::s(&v["id"])).collect();
    let mut rows: Vec<Value> = Vec::new();
    for v in &versions {
        let id = js::s(&v["id"]);
        let t = sum(&|r| vid(r) == id && !js::truthy(&r["holdout"]));
        let c = sum(&|r| {
            js::truthy(&r["holdout"]) && js::s(&r["would_be"]) == id && !r["would_be"].is_null()
        });
        if v["status"] != "ready" && t.views == 0. && c.views == 0. {
            continue;
        }
        let mut m = Map::new();
        for k in ["id", "name", "letter", "color"] {
            m.insert(k.into(), v[k].clone());
        }
        m.insert("kind".into(), json!("audience"));
        ext(&mut m, t.val());
        m.insert("rate".into(), rate(t.fills, t.visitors));
        m.insert("control".into(), json!({ "visitors": js::n(c.visitors), "fills": js::n(c.fills), "rate": rate(c.fills, c.visitors) }));
        m.insert("lift".into(), verdict(&t.val(), &c.val()));
        rows.push(Value::Object(m));
    }
    let comp = sum(&|r| vid(r).starts_with("company:"));
    if comp.views != 0. || comp.fills != 0. {
        let mut m = Map::new();
        m.insert("id".into(), json!("company"));
        m.insert("name".into(), json!(COMPANY_META.0));
        m.insert("letter".into(), json!(COMPANY_META.1));
        m.insert("color".into(), json!(COMPANY_META.2));
        m.insert("kind".into(), json!("company"));
        ext(&mut m, comp.val());
        m.insert("rate".into(), rate(comp.fills, comp.visitors));
        rows.push(Value::Object(m));
    }
    let b = sum(&|r| vid(r) == "base");
    let mut m = Map::new();
    m.insert("id".into(), json!(BASE_META.0));
    m.insert("name".into(), json!(BASE_META.1));
    m.insert("letter".into(), json!(BASE_META.2));
    m.insert("color".into(), json!(BASE_META.3));
    m.insert("kind".into(), json!("base"));
    ext(&mut m, b.val());
    m.insert("rate".into(), rate(b.fills, b.visitors));
    rows.push(Value::Object(m));

    let all = sum(&|_| true);
    let pooled_t =
        sum(&|r| is_version(&vid(r)) && known.contains(&vid(r)) && !js::truthy(&r["holdout"]));
    let pooled_c = sum(&|r| js::truthy(&r["holdout"]));
    let lift = if pooled_t.views != 0. || pooled_c.views != 0. {
        verdict(&pooled_t.val(), &pooled_c.val())
    } else {
        Value::Null
    };

    fn by_rate(mut v: Vec<&Value>) -> Vec<&Value> {
        let rt = |r: &Value| r["rate"].as_f64().unwrap_or(0.);
        v.sort_by(|a, b| {
            rt(b)
                .partial_cmp(&rt(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        v
    }
    let cand = by_rate(
        rows.iter()
            .filter(|r| {
                r["kind"] == "audience"
                    && !r["rate"].is_null()
                    && r["lift"]["sure"] == true
                    && f(&r["lift"], "pts") > 0.
            })
            .collect(),
    );
    let best = by_rate(
        rows.iter()
            .filter(|r| r["kind"] == "audience" && !r["rate"].is_null())
            .collect(),
    )
    .first()
    .map(|r| js::s(&r["id"]));
    let leader = match (&best, cand.first()) {
        (Some(b), Some(c)) if js::s(&c["id"]) == *b => json!(b),
        _ => Value::Null,
    };

    let accounts = i["accounts"].as_array().cloned().unwrap_or_default();
    let acc = |id: &str| accounts.iter().rev().find(|a| js::s(&a["id"]) == id);
    let vfind = |id: &str| versions.iter().find(|v| js::s(&v["id"]) == id);
    let vname = |id: &str| -> String {
        if id == "base" {
            BASE_META.1.into()
        } else if id.starts_with("company:") {
            "Company page".into()
        } else {
            vfind(id).map_or("Earlier version".into(), |v| js::s(&v["name"]))
        }
    };
    let vcolor = |id: &str| -> Value {
        if id == "base" {
            json!(BASE_META.3)
        } else if id.starts_with("company:") {
            json!(COMPANY_META.2)
        } else {
            vfind(id).map_or(json!(BASE_META.3), |v| v["color"].clone())
        }
    };
    let company_rows: Vec<Value> = i["companies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let a = acc(&js::s(&c["account_id"]))?;
            let v = js::s(&c["version_id"]);
            let events: Vec<Value> = c["events"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|e| {
                    let t = e[0].as_f64().unwrap_or(0.);
                    json!({ "at": js::iso((t * 1000.) as i64), "kind": if e[1] == "form" { "form" } else { "view" }, "version": vname(&js::s(&e[2])) })
                })
                .collect();
            let mut m = Map::new();
            m.insert("id".into(), a["id"].clone());
            m.insert("name".into(), a["name"].clone());
            for k in ["domain", "logo"] {
                if !a[k].is_null() {
                    m.insert(k.into(), a[k].clone());
                }
            }
            m.insert("versionId".into(), c["version_id"].clone());
            m.insert("versionName".into(), json!(vname(&v)));
            m.insert("color".into(), vcolor(&v));
            m.insert("firstView".into(), c["first_view"].clone());
            m.insert("lastAt".into(), c["last_at"].clone());
            m.insert("views".into(), c["views"].clone());
            m.insert("booked".into(), json!(f(c, "fills") > 0.));
            m.insert("events".into(), Value::Array(events));
            Some(Value::Object(m))
        })
        .collect();

    let mut pipeline = Value::Null;
    if let Some(deals) = i["deals"].as_array().filter(|d| !d.is_empty()) {
        let mut engaged: Vec<String> = Vec::new();
        for c in &company_rows {
            let d = js::s(&c["domain"]).to_lowercase();
            if !d.is_empty() && !engaged.contains(&d) {
                engaged.push(d);
            }
        }
        let curs: Vec<String> = deals
            .iter()
            .map(|d| js::s(&d["currency"]).to_uppercase())
            .collect();
        let cur = most_common(&curs);
        let ds: Vec<&Value> = deals
            .iter()
            .filter(|d| js::s(&d["currency"]).to_uppercase() == cur)
            .collect();
        let is_e = |d: &Value| engaged.contains(&js::s(&d["domain"]).to_lowercase());
        let e: f64 = ds.iter().filter(|d| is_e(d)).map(|d| f(d, "amount")).sum();
        let r: f64 = ds.iter().filter(|d| !is_e(d)).map(|d| f(d, "amount")).sum();
        let rest_n = (accounts.len() as f64 - engaged.len() as f64).max(0.);
        let per_e = if engaged.is_empty() {
            0.
        } else {
            e / engaged.len() as f64
        };
        let per_r = if rest_n != 0. { r / rest_n } else { 0. };
        if e > 0. || r > 0. {
            pipeline = json!({ "engaged": js::n(e), "rest": js::n(r), "currency": cur, "perEngaged": js::n(per_e), "perRest": js::n(per_r),
                "ratio": if per_r > 0. && per_e > 0. { js::n(per_e / per_r) } else { Value::Null }, "deals": ds.len() });
        }
    }
    let total = f(i, "totalVisitors");
    json!({
        "range": i["range"], "from": js::iso(from), "to": js::iso(now_ms), "holdout": i["holdout"],
        "totals": { "visitors": i["totalVisitors"], "views": js::n(all.views), "fills": js::n(all.fills), "rate": rate(all.fills, total) },
        "lift": lift, "companies": { "engaged": company_rows.len(), "targets": accounts.len() }, "pipeline": pipeline, "rows": rows, "leader": leader,
        "companyRows": company_rows, "computedAt": js::iso(now_ms),
    })
}
fn most_common(xs: &[String]) -> String {
    let mut m: Vec<(String, usize)> = Vec::new();
    for x in xs {
        match m.iter_mut().find(|(k, _)| k == x) {
            Some(e) => e.1 += 1,
            None => m.push((x.clone(), 1)),
        }
    }
    m.sort_by_key(|x| std::cmp::Reverse(x.1));
    m.first().map(|x| x.0.clone()).unwrap_or_default()
}
