//! Ads' views (the app's `lib/views/ads.ts`): campaign cards (Google and Meta), the keyword plan, results, the report,
//! Meta, ad variants, past plans, the planner, a campaign's and an ad set's pages, and the keyword tools.
use super::kit::*;
use crate::toolkit::js;
use serde_json::{Map, Value, json};

pub const VIEWS: &[&str] = &[
    "ads.home",
    "ads.profile",
    "ads.campaigns",
    "ads.keywordPlan",
    "ads.results",
    "ads.report",
    "ads.meta",
    "ads.variants",
    "ads.pastPlans",
    "ads.planner",
];
pub const THINGS: &[&str] = &["ads.campaign", "ads.metaSet"];
pub const LISTS: &[&str] = &["ads.planKeywords"];
pub const TOOLS: &[&str] = &["ads.tool.ideas", "ads.tool.bids", "ads.tool.volume"];

/* ---------------------------------------------------------------- Google's number formats (ads/_ui/format.ts) */

/// `n.toLocaleString("en-US", { minimumFractionDigits: d, maximumFractionDigits: d })`.
fn locale_fixed(x: f64, d: usize) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "∞" } else { "-∞" }.into();
    }
    // The shortest digits that read back as x, then rounded half away from zero at d places.
    let s = format!("{}", x.abs());
    let (i, f) = s.split_once('.').unwrap_or((&s, ""));
    let mut digits: Vec<u8> = i.bytes().chain(f.bytes()).map(|b| b - b'0').collect();
    let int_len = i.len();
    let keep = int_len + d;
    let mut frac_digits: Vec<u8> = f.bytes().map(|b| b - b'0').collect();
    frac_digits.resize(d.max(frac_digits.len()), 0);
    digits.truncate(int_len);
    digits.extend(frac_digits.iter().copied());
    let up = digits.get(keep).is_some_and(|&x| x >= 5);
    digits.truncate(keep);
    if up {
        let mut k = digits.len();
        loop {
            if k == 0 {
                digits.insert(0, 1);
                break;
            }
            k -= 1;
            if digits[k] == 9 {
                digits[k] = 0;
            } else {
                digits[k] += 1;
                break;
            }
        }
    }
    let (int, frac) = digits.split_at(digits.len() - d);
    let int: String = int.iter().map(|d| char::from(b'0' + d)).collect();
    let int = int.trim_start_matches('0');
    let int = if int.is_empty() { "0" } else { int };
    let mut out = String::new();
    for (k, c) in int.chars().enumerate() {
        if k > 0 && (int.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if d > 0 {
        out.push('.');
        out.extend(frac.iter().map(|d| char::from(b'0' + d)));
    }
    let zero = digits.iter().all(|&x| x == 0);
    if x.is_sign_negative() && !zero {
        format!("-{out}")
    } else {
        out
    }
}
/// `usd(n, d)`: "$1,240.00".
fn usd(v: f64, d: usize) -> String {
    format!("${}", locale_fixed(v, d))
}
/// `usd(x)` on a value (undefined throws).
fn usd_of(v: &Value, d: usize) -> Result<String, Crash> {
    match v {
        Value::Null => Err(Crash(
            "Cannot read properties of undefined (reading 'toLocaleString')".into(),
        )),
        Value::Number(_) => Ok(usd(n(v), d)),
        _ => Ok(format!("${}", t(v))),
    }
}
/// `num(n)`: whole, with commas.
fn num(x: f64) -> String {
    js::locale(js::round(x))
}
/// `pct(a, b)`: "3.10%", or "—" without a base.
fn pct(a: f64, b: f64) -> String {
    if b != 0.0 && !b.is_nan() {
        format!("{}%", to_fixed((a / b) * 100.0, 2))
    } else {
        "—".into()
    }
}
fn plural(k: usize, one: &str) -> String {
    format!(
        "{k} {}",
        if k == 1 {
            one.to_owned()
        } else {
            format!("{one}s")
        }
    )
}
/// `split(total, weights, money)`: parts that add up exactly (the remainder goes to the first).
fn split_parts(total: f64, weights: &[f64], money: bool) -> Vec<f64> {
    let sum: f64 = weights.iter().fold(0.0, |s, w| s + w);
    let mut parts: Vec<f64> = weights
        .iter()
        .map(|w| {
            if money {
                js::round(((total * w) / sum) * 100.0) / 100.0
            } else {
                ((total * w) / sum).floor()
            }
        })
        .collect();
    let diff = total - parts.iter().fold(0.0, |s, p| s + p);
    let first = parts.first().copied().unwrap_or(f64::NAN);
    let v = if money {
        js::round((first + diff) * 100.0) / 100.0
    } else {
        first + diff
    };
    if parts.is_empty() {
        parts.push(v);
    } else {
        parts[0] = v;
    }
    parts
}

/* ---------------------------------------------------------------- Google campaigns */

/// What last changed on each Google campaign (the card shows the first).
fn google_changes(id: &str) -> Option<Value> {
    Some(match id {
        "c1" => {
            json!([{ "t": "Added 2 brand keywords", "when": "Dec 2" }, { "t": "Budget $15 → $20/day", "when": "Nov 12" }])
        }
        "c2" => {
            json!([{ "t": "Budget $30 → $40/day", "when": "Nov 26" }, { "t": "Added 3 negatives: free, jobs, template", "when": "Nov 20" }])
        }
        "c3" => json!([]),
        "c4" => json!([{ "t": "Paused by you", "when": "Nov 28" }]),
        _ => return None,
    })
}
type Shape = (
    &'static [(&'static str, f64)],
    &'static [(&'static str, &'static str, f64, f64)],
    &'static [[&'static str; 2]],
);
fn shape(id: &str) -> Option<Shape> {
    match id {
        "c1" => Some((
            &[("Fernway brand", 4.0), ("Fernway login", 1.0)],
            &[
                ("fernway", "Phrase", 9.0, 3.0),
                ("[fernway contract software]", "Exact", 9.0, 2.0),
                ("fernway login", "Phrase", 8.0, 1.0),
            ],
            &[
                [
                    "Fernway · Contract Software for 50–500",
                    "Every renewal date in one list. SOC 2 Type II.",
                ],
                [
                    "Fernway Login · Your Contracts",
                    "Sign in to Fernway and find any clause in 3 seconds.",
                ],
            ],
        )),
        "c3" => Some((
            &[("Contract renewals", 2.0), ("Renewal tracking", 1.0)],
            &[
                ("contract renewal software", "Phrase", 6.0, 3.0),
                ("[contract renewal tracking]", "Exact", 7.0, 2.0),
                ("renewal reminders", "Phrase", 5.0, 1.0),
            ],
            &[
                [
                    "Never Miss a Contract Renewal",
                    "Fernway flags every renewal before the notice window closes.",
                ],
                [
                    "Renewal Tracking for Small Teams",
                    "Owners get reminders by email. Set up in a day.",
                ],
            ],
        )),
        "c4" => Some((
            &[("Clause library", 1.0)],
            &[
                ("clause library software", "Phrase", 6.0, 2.0),
                ("[clause library]", "Exact", 5.0, 1.0),
            ],
            &[[
                "A Clause Library That Stays Current",
                "Search 4,000 contracts by what they say.",
            ]],
        )),
        _ => None,
    }
}
/// A campaign's ad groups, keywords, search terms and ads (c2 from the account's data, the others split by weight).
fn google_parts(f: &Fx, c: &Value) -> Result<(Value, Value, Value, Value), Crash> {
    let id = t(p(c, "id")?);
    if id == "c2" {
        let groups = f.a("AD_GROUPS").iter().map(|a| json!({ "name": g(a, "name"), "status": g(a, "status"), "clicks": g(a, "clicks"), "cost": g(a, "cost"), "conv": g(a, "conv") })).collect();
        let keywords = f.a("KEYWORDS").iter().map(|k| json!({ "kw": g(k, "kw"), "match": g(k, "match"), "qs": g(k, "qs"), "clicks": g(k, "clicks"), "cpc": g(k, "cpc"), "conv": g(k, "conv") })).collect();
        let ads = json!([
            [
                "CLM Software for Small Teams",
                "Every renewal date in one list. Set up in a day, not a quarter."
            ],
            [
                "Contract Management, Minus the Setup",
                "Move your contracts in a week. No implementation fees."
            ]
        ]);
        return Ok((
            Value::Array(groups),
            Value::Array(keywords),
            f.v("SEARCH_TERMS").clone(),
            ads,
        ));
    }
    let Some((groups, kws, ads)) = shape(&id) else {
        return Err(Crash(
            "Cannot read properties of undefined (reading 'groups')".into(),
        ));
    };
    let w: Vec<f64> = groups.iter().map(|x| x.1).collect();
    let (clicks, cost, conv) = (n(g(c, "clicks")), n(g(c, "cost")), n(g(c, "conv")));
    let (gc, gcost, gconv) = (
        split_parts(clicks, &w, false),
        split_parts(cost, &w, true),
        split_parts(conv, &w, false),
    );
    let kw: Vec<f64> = kws.iter().map(|x| x.3).collect();
    let (kc, kconv) = (
        split_parts(clicks, &kw, false),
        split_parts(conv, &kw, false),
    );
    let groups = groups
        .iter()
        .enumerate()
        .map(|(i, (name, _))| json!({ "name": name, "status": g(c, "status"), "clicks": jn(gc[i]), "cost": jn(gcost[i]), "conv": jn(gconv[i]) }))
        .collect();
    let keywords = kws
        .iter()
        .enumerate()
        .map(|(i, (k, m, qs, _))| json!({ "kw": k, "match": m, "qs": qs, "clicks": jn(kc[i]), "cpc": g(c, "cpc"), "conv": jn(kconv[i]) }))
        .collect();
    Ok((
        Value::Array(groups),
        Value::Array(keywords),
        json!([]),
        json!(ads),
    ))
}

/* ---------------------------------------------------------------- Meta ad sets */

fn meta_sets(f: &Fx) -> Vec<Value> {
    distinct(f.a("META_ADS").iter().map(|a| g(a, "set").clone()))
}
fn set_ads(f: &Fx, name: &Value) -> Vec<Value> {
    f.a("META_ADS")
        .iter()
        .filter(|a| js::strict_eq(g(a, "set"), name) || (name.is_null() && g(a, "set").is_null()))
        .cloned()
        .collect()
}
fn sum_of(xs: &[Value], k: &str) -> f64 {
    sum(xs, |x| n(g(x, k)))
}
/// The changes that name one of these ads.
fn changes_for(f: &Fx, ads: &[Value]) -> Result<Vec<Value>, Crash> {
    let mut out = vec![];
    for c in f.a("CHANGES") {
        let line = text(g(c, "t"), "includes")?;
        if ads.iter().any(|a| line.contains(&t(g(a, "name")))) {
            out.push(c.clone());
        }
    }
    Ok(out)
}

fn cards(f: &Fx) -> Result<Vec<Value>, Crash> {
    let mut out = vec![];
    for c in f.a("CAMPAIGNS") {
        let id = t(g(c, "id"));
        let last = google_changes(&id)
            .and_then(|v| v.as_array().and_then(|a| a.first().cloned()))
            .map_or_else(
                || "none this month".to_owned(),
                |v| {
                    let line = t(&v["t"]);
                    let mut ch = line.chars();
                    let first: String = ch
                        .next()
                        .map(|x| x.to_lowercase().collect())
                        .unwrap_or_default();
                    format!("{first}{} · {}", ch.as_str(), t(&v["when"]))
                },
            );
        let (cost, conv) = (g(c, "cost"), g(c, "conv"));
        let conversions = if truthy(conv) {
            format!("{} · {} each", t(conv), usd(n(cost) / n(conv), 2))
        } else {
            "none yet".into()
        };
        out.push(obj(vec![
            ("id", def(g(c, "id"))),
            ("name", def(g(c, "name"))),
            ("sub", Some(json!(format!("Google Ads · {} · {}/day", t(g(c, "type")), usd_of(g(c, "budget"), 0)?)))),
            ("platform", Some(json!("Google Ads"))),
            ("spend", def(cost)),
            ("leads", def(conv)),
            ("on", Some(json!(is(g(c, "status"), "Enabled")))),
            (
                "facts",
                Some(json!([
                    obj(vec![("label", Some(json!("Status"))), ("text", def(g(c, "status")))]),
                    { "label": "Spend", "text": format!("{} · last 30 days", usd_of(cost, 2)?) },
                    { "label": "Conversions", "text": conversions },
                    { "label": "Clicks", "text": format!("{} · CTR {}", num(n(g(c, "clicks"))), pct(n(g(c, "clicks")), n(g(c, "impr")))) },
                    { "label": "Last change", "text": last },
                ])),
            ),
        ]));
    }
    for (i, s) in meta_sets(f).iter().enumerate() {
        let ads = set_ads(f, s);
        let (spend, leads) = (sum_of(&ads, "spend"), sum_of(&ads, "leads"));
        let active: Vec<Value> = ads
            .iter()
            .filter(|a| is(g(a, "status"), "Active"))
            .cloned()
            .collect();
        let change = changes_for(f, &ads)?.into_iter().next();
        let last = match change {
            Some(c) => {
                let line = t(&c["t"]).replace(['“', '”'], "");
                format!(
                    "{line} · {}",
                    first_part(&c["when"], " ")?.as_str().unwrap_or("")
                )
            }
            None => "none this month".into(),
        };
        out.push(json!({
            "id": format!("meta{}", i + 1), "name": s,
            "sub": format!("Meta · {} · {}/day", plural(ads.len(), "ad"), usd(sum_of(&active, "budget"), 0)),
            "platform": "Meta", "spend": jn(spend), "leads": jn(leads), "on": !active.is_empty(),
            "facts": [
                { "label": "Status", "text": format!("{} of {} ads running", active.len(), ads.len()) },
                { "label": "Spend", "text": format!("{} · last 4 weeks", usd(spend, 0)) },
                { "label": "Leads", "text": format!("{} · {} each", js::num_str(leads), usd(spend / leads.max(1.0).max(if leads.is_nan() { f64::NAN } else { 1.0 }), 2)) },
                { "label": "Last change", "text": last },
            ],
        }));
    }
    Ok(out)
}

/// Google Ads by week, oldest first; the last 4 weeks add up to the campaigns' 30-day totals.
const WEEKS: [(&str, f64, f64, f64); 8] = [
    ("Oct 12", 260.0, 80.0, 2.0),
    ("Oct 19", 270.0, 84.0, 3.0),
    ("Oct 26", 281.0, 86.0, 3.0),
    ("Nov 2", 290.0, 90.0, 3.0),
    ("Nov 9", 290.0, 88.0, 3.0),
    ("Nov 16", 305.0, 94.0, 3.0),
    ("Nov 23", 318.0, 97.0, 4.0),
    ("Nov 30", 327.0, 103.0, 4.0),
];
fn kw_match(kw: &Value) -> &'static str {
    let s = t(kw);
    let inner = s.strip_prefix('[').and_then(|x| x.strip_suffix(']'));
    if inner.is_some_and(|x| !x.contains(['\n', '\r', '\u{2028}', '\u{2029}'])) {
        "Exact"
    } else {
        "Phrase"
    }
}
fn plan_rows(f: &Fx) -> Vec<Value> {
    let mut out = vec![];
    for c in f.a("PLAN") {
        for gr in a(g(c, "groups")) {
            for kw in a(g(gr, "kws")) {
                let page = match g(gr, "page").as_str() {
                    Some("live") => "Live",
                    Some("draft") => "Draft",
                    _ => "None",
                };
                out.push(json!({
                    "kw": kw, "campaign": g(c, "name"), "group": g(gr, "name"),
                    "match": if truthy(g(gr, "broad")) { "Broad" } else { kw_match(kw) }, "page": page,
                }));
            }
        }
    }
    out
}
fn range_label(r: &str) -> Option<&'static str> {
    match r {
        "7" => Some("Last 7 days"),
        "30" => Some("Last 30 days"),
        "90" => Some("Last 90 days"),
        _ => None,
    }
}

pub fn build(f: &Fx, tk: &Tk, kind: Kind, id: &str, arg: &Value) -> Option<Out> {
    let campaigns = f.a("CAMPAIGNS");
    let out = match (kind, id) {
        (Kind::Views, "ads.home") => Ok(media_home(tk, f.a("WORK"))),
        (Kind::Views, "ads.profile") => Ok(media_profile(tk, f, "ads")),
        (Kind::Views, "ads.campaigns") => cards(f).map(|list| {
            let google = count(&list, |c| is(g(c, "platform"), "Google Ads"));
            tk.page(
                json!({
                    "google": google, "meta": list.len() - google, "total": list.len(), "on": count(&list, |c| truthy(g(c, "on"))),
                    "spent": jn(sum_of(&list, "spend")), "results": jn(sum_of(&list, "leads")), "planPrice": "$0.90",
                }),
                list,
            )
        }),
        (Kind::Views, "ads.keywordPlan") => {
            let rows = plan_rows(f);
            let fc = f.a("FORECAST");
            Ok(tk.page(
                json!({
                    "campaigns": distinct(rows.iter().map(|r| r["campaign"].clone())).len(),
                    "groups": distinct(rows.iter().map(|r| json!(format!("{}/{}", t(&r["campaign"]), t(&r["group"]))))).len(),
                    "keywords": rows.len(),
                    "draftPages": distinct(rows.iter().filter(|r| is(&r["page"], "Draft")).map(|r| r["group"].clone())).len(),
                    "forecastClicks": jn(sum_of(fc, "clicks")), "forecastCost": jn(sum_of(fc, "cost")), "addPrice": "$0.002 a keyword",
                }),
                rows,
            ))
        }
        (Kind::Views, "ads.results") => {
            let (cost, clicks, conv, impr) = (sum_of(campaigns, "cost"), sum_of(campaigns, "clicks"), sum_of(campaigns, "conv"), sum_of(campaigns, "impr"));
            let prev = WEEKS[..4].iter().fold((0.0, 0.0, 0.0), |a, w| (a.0 + w.1, a.1 + w.2, a.2 + w.3));
            let ch = |now: f64, was: f64| jn(js::round(((now - was) / was) * 100.0));
            let weeks: Vec<Value> = WEEKS.iter().map(|w| json!({ "label": w.0, "cost": w.1, "clicks": w.2, "conv": w.3 })).collect();
            Ok(tk.page(
                json!({
                    "cost": jn(cost), "clicks": jn(clicks), "conv": jn(conv), "impr": jn(impr),
                    "costChange": ch(cost, prev.0), "clicksChange": ch(clicks, prev.1), "convChange": ch(conv, prev.2),
                    "cpaChange": ch(cost / conv, prev.0 / prev.2), "weeks": weeks,
                }),
                campaigns.to_vec(),
            ))
        }
        (Kind::Views, "ads.report") => {
            let range = {
                let r = g(arg, "range");
                if r.is_null() { "30".to_owned() } else { t(r) }
            };
            let k = {
                // An unknown range (toString… included: the app's lookup found a function there) is 30 days.
                let x = g(f.v("RANGE_SCALE"), &range);
                if x.is_null() { 1.0 } else { n(x) }
            };
            let rows: Vec<Value> = campaigns
                .iter()
                .map(|c| {
                    with(c, vec![
                        ("impr", jn(n(g(c, "impr")) * k)),
                        ("clicks", jn(n(g(c, "clicks")) * k)),
                        ("cost", jn(n(g(c, "cost")) * k)),
                        ("conv", jn(n(g(c, "conv")) * k)),
                    ])
                })
                .collect();
            let summary = json!({
                    "range": range, "rangeLabel": range_label(&range).unwrap_or("Last 30 days"), "count": rows.len(),
                    "budget": jn(sum_of(campaigns, "budget")),
                    "impr": jn(sum_of(&rows, "impr")), "clicks": jn(sum_of(&rows, "clicks")), "cost": jn(sum_of(&rows, "cost")), "conv": jn(sum_of(&rows, "conv")),
                    "drill": { "groups": f.v("AD_GROUPS"), "keywords": f.v("KEYWORDS"), "terms": f.v("SEARCH_TERMS") },
            });
            Ok(tk.page(summary, rows))
        }
        (Kind::Views, "ads.meta") => {
            let weeks = f.a("META_WEEKS");
            let (spend, leads) = (sum_of(weeks, "spend"), sum_of(weeks, "leads"));
            Ok(tk.page(
                json!({
                    "spend": jn(spend), "leads": jn(leads), "cpl": jn(spend / leads), "target": 60,
                    "adsCount": f.a("META_ADS").len(), "changesCount": f.a("CHANGES").len(), "ads": f.v("META_ADS"), "changes": f.v("CHANGES"),
                }),
                weeks.to_vec(),
            ))
        }
        (Kind::Views, "ads.variants") => {
            let groups: Vec<Value> = f.a("PLAN").iter().flat_map(|c| a(g(c, "groups")).iter().map(|gr| g(gr, "name").clone())).collect();
            Ok(tk.page(obj(vec![("rsa", def(f.v("RSA"))), ("groups", Some(Value::Array(groups)))]), vec![]))
        }
        (Kind::Views, "ads.pastPlans") => Ok(tk.page(json!({ "count": f.a("PAST_PLANS").len() }), f.a("PAST_PLANS").to_vec())),
        (Kind::Views, "ads.planner") => {
            let groups: Vec<Value> = f
                .a("PLAN")
                .iter()
                .flat_map(|c| a(g(c, "groups")).iter().map(move |gr| json!({ "name": g(gr, "name"), "campaign": g(c, "name"), "page": g(gr, "page") })))
                .collect();
            let fc = f.a("FORECAST");
            let mut s = Map::new();
            for (k, v) in [
                ("toReview", json!(812)),
                ("goodFits", json!(214)),
                ("toCheck", json!(38)),
                ("inPlan", json!(186)),
                ("discarded", json!(414)),
                ("built", json!("Dec 6, 9:40 AM")),
                ("buildCost", json!("$0.88 (SpyFu $0.84, DataForSEO $0.04)")),
                ("ideas", f.v("IDEAS").clone()),
                ("plan", f.v("PLAN").clone()),
                ("negatives", f.v("NEGATIVES").clone()),
                ("negativesTotal", json!(42)),
                ("organized", json!({ "campaigns": 3, "groups": 9, "keywords": 186, "negatives": 42 })),
                ("forecast", f.v("FORECAST").clone()),
                ("forecastTotal", json!({ "budget": jn(sum_of(fc, "budget")), "clicks": jn(sum_of(fc, "clicks")), "cost": jn(sum_of(fc, "cost")), "conv": jn(sum_of(fc, "conv")) })),
                ("loose", json!(["clm pricing", "contract repository", "redlining software", "vendor contract tracking", "contract approval workflow"])),
                ("looseTotal", json!(12)),
                ("livePages", json!(count(&groups, |gr| is(&gr["page"], "live")))),
                ("draftPages", json!(count(&groups, |gr| is(&gr["page"], "draft")))),
            ] {
                if k == "livePages" {
                    s.insert("adGroups".into(), Value::Array(groups.clone()));
                }
                if !v.is_null() {
                    s.insert(k.into(), v);
                }
            }
            Ok(tk.page(Value::Object(s), vec![]))
        }
        // No such campaign and none to fall back on: the app crashes; we answer 404.
        (Kind::Things, "ads.campaign")
            if find(campaigns, |x| is(g(x, "id"), &t(arg))).is_null() && at(campaigns, 1).is_null() =>
        {
            return Some(Err(Fail::NotFound("That campaign isn't in Ads".into())));
        }
        (Kind::Things, "ads.campaign") => (|| {
            let id = t(arg);
            let c = find(campaigns, |x| is(g(x, "id"), &id));
            let c = if c.is_null() { at(campaigns, 1) } else { c };
            let (groups, keywords, terms, ads) = google_parts(f, c)?;
            let good = count(a(&terms), |x| is(g(x, "kind"), "good"));
            let changes = google_changes(&t(g(c, "id"))).unwrap_or_else(|| json!([]));
            Ok(tk.page(
                json!({
                    "campaign": c, "groups": groups, "keywords": keywords, "terms": terms, "ads": ads, "changes": changes,
                    "goodTerms": good, "badTerms": a(&terms).len() - good,
                }),
                vec![],
            ))
        })(),
        (Kind::Things, "ads.metaSet") => (|| {
            let sets = meta_sets(f);
            let id = t(arg);
            let idx = js::to_number(&Value::String(id.replacen("meta", "", 1))) - 1.0;
            let name = if idx >= 0.0 && idx.fract() == 0.0 && (idx as usize) < sets.len() { sets[idx as usize].clone() } else { at(&sets, 0).clone() };
            let ads = set_ads(f, &name);
            let (spend, leads) = (sum_of(&ads, "spend"), sum_of(&ads, "leads"));
            let active: Vec<Value> = ads.iter().filter(|x| is(g(x, "status"), "Active")).cloned().collect();
            let weeks = f.a("META_WEEKS");
            let w_spend = split_parts(spend, &weeks.iter().map(|w| n(g(w, "spend"))).collect::<Vec<_>>(), false);
            let w_leads = split_parts(leads, &weeks.iter().map(|w| n(g(w, "leads"))).collect::<Vec<_>>(), false);
            let all = sum_of(f.a("META_ADS"), "spend");
            let rows: Vec<Value> = weeks
                .iter()
                .enumerate()
                .map(|(i, w)| json!({ "w": g(w, "w"), "spend": jn(w_spend.get(i).copied().unwrap_or(f64::NAN)), "leads": jn(w_leads.get(i).copied().unwrap_or(f64::NAN)) }))
                .collect();
            let set_rows: Vec<Value> = sets
                .iter()
                .map(|s| {
                    let a = set_ads(f, s);
                    json!({ "s": s, "ads": a.len(), "sp": jn(sum_of(&a, "spend")), "l": jn(sum_of(&a, "leads")) })
                })
                .collect();
            Ok(tk.page(
                obj(vec![
                    ("name", def(&name)),
                    ("ads", Some(Value::Array(ads.clone()))),
                    ("activeCount", Some(json!(active.len()))),
                    ("daily", Some(jn(sum_of(&active, "budget")))),
                    ("spend", Some(jn(spend))),
                    ("leads", Some(jn(leads))),
                    ("shareOfSpend", Some(jn(js::round((spend / all) * 100.0)))),
                    ("weeks", Some(Value::Array(rows))),
                    ("sets", Some(Value::Array(set_rows))),
                    ("changes", Some(Value::Array(changes_for(f, &ads)?))),
                ]),
                vec![],
            ))
        })(),
        (Kind::Lists, "ads.planKeywords") => {
            let list: Vec<Value> = plan_rows(f).into_iter().map(|r| json!({ "kw": r["kw"], "campaign": r["campaign"], "group": r["group"] })).collect();
            Ok(table_page(
                tk,
                "Google Ads plan: Competitor keywords",
                ["keyword", "keywords"],
                vec![col("kw", "Keyword", "text", 280, false), col("campaign", "Campaign", "pick", 200, false), col("group", "Ad group", "text", 200, false)],
                &list,
            ))
        }
        (Kind::Actions, "ads.tool.ideas") => (|| {
            let mut list = vec![];
            for i in f.a("IDEAS") {
                list.push(json!({ "kw": g(i, "kw"), "vol": g(i, "vol"), "comp": g(i, "comp"), "low": format!("${}", fixed(g(i, "low"), 2)?), "high": format!("${}", fixed(g(i, "high"), 2)?) }));
            }
            Ok(table_page(
                tk,
                &format!("Keyword ideas · {}", t(p(arg, "seed")?)),
                ["keyword", "keywords"],
                vec![
                    col("kw", "Keyword", "text", 280, false),
                    col("vol", "Avg. monthly searches", "number", 150, true),
                    col("comp", "Competition", "pick", 110, false),
                    col("low", "Top of page (low)", "number", 130, true),
                    col("high", "Top of page (high)", "number", 130, true),
                ],
                &list,
            ))
        })(),
        (Kind::Actions, "ads.tool.bids") => (|| {
            let site = Value::String(t(p(arg, "site")?));
            let mut list = vec![];
            for i in f.a("IDEAS") {
                let by = p(i, "by")?;
                let has = match by {
                    Value::Array(xs) => includes(xs, &site),
                    Value::String(s) => s.contains(&t(&site)),
                    _ => return Err(Crash("i.by.includes is not a function".into())),
                };
                if has {
                    list.push(json!({ "kw": g(i, "kw"), "vol": g(i, "vol"), "cpc": format!("${}", to_fixed((n(g(i, "low")) + n(g(i, "high"))) / 2.0, 2)) }));
                }
            }
            Ok(table_page(
                tk,
                &format!("Bids · {}", t(g(arg, "site"))),
                ["keyword", "keywords"],
                vec![col("kw", "Keyword", "text", 280, false), col("vol", "Searches", "number", 100, true), col("cpc", "Est. CPC", "number", 100, true)],
                &list,
            ))
        })(),
        (Kind::Actions, "ads.tool.volume") => (|| {
            let kws = t(p(arg, "kws")?);
            let vols = [2900, 320, 880, 140];
            let list: Vec<Value> = kws.split(',').enumerate().map(|(i, k)| json!({ "kw": js::trim(k), "vol": vols[i % 4] })).collect();
            Ok(table_page(tk, "Search volume", ["keyword", "keywords"], vec![col("kw", "Keyword", "text", 280, false), col("vol", "Monthly searches", "number", 140, true)], &list))
        })(),
        _ => return None,
    };
    Some(out.map_err(Fail::from))
}
