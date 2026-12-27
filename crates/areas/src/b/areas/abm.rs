//! ABM's views from its records (the app's `lib/views/abm.ts`): the demo company's ABM (a company with its own ABM gets
//! most of these from its ABM document instead, see [`super::own`]). Accounts, people, signals, stage changes, Work,
//! plays, buying groups, results, spend, ICPs, candidates, ads, scoring, connections, the Library tables and the
//! buying group, research and website visit tools.
use super::kit::*;
use crate::toolkit::js;
use serde_json::{Value, json};

pub const VIEWS: &[&str] = &[
    "abm.home",
    "abm.accounts",
    "abm.people",
    "abm.willow",
    "abm.signals",
    "abm.stageChanges",
    "abm.work",
    "abm.needs",
    "abm.plays",
    "abm.buyingGroups",
    "abm.results",
    "abm.spend",
    "abm.icps",
    "abm.candidates",
    "abm.adLibrary",
    "abm.ourAds",
    "abm.adsByAccount",
    "abm.tailored",
    "abm.scoring",
    "abm.connections",
];
pub const THINGS: &[&str] = &["abm.play", "abm.group"];
pub const LISTS: &[&str] = &["abm.list.accounts", "abm.list.people", "abm.list.group"];
pub const TOOLS: &[&str] = &["abm.tool.group", "abm.tool.research", "abm.tool.visits"];

/// What finding one person costs.
const PER_PERSON: f64 = 0.4;

/// The demo's big made-up list (`bigList` in the data module): names from parts.
pub fn big_list(count: usize, offset: usize) -> Vec<Value> {
    const P1: [&str; 16] = [
        "North", "South", "East", "West", "Lake", "River", "Pine", "Oak", "Maple", "Cedar", "Bay",
        "Hill", "Stone", "Glen", "Fair", "Green",
    ];
    const P2: [&str; 10] = [
        "field", "brook", "view", "ridge", "point", "haven", "wood", "port", "dale", "mont",
    ];
    const P3: [&str; 8] = [
        "Health",
        "Bank",
        "Medical Center",
        "Credit Union",
        "Hospital",
        "Savings",
        "Health System",
        "Trust",
    ];
    (0..count)
        .map(|i| {
            let k = i + offset;
            let name = format!("{}{} {}", P1[k % P1.len()], P2[(k / P1.len()) % P2.len()], P3[k % P3.len()]);
            let bank = ["Bank", "Credit", "Savings", "Trust"].iter().any(|w| name.contains(w));
            let domain: String = name.to_lowercase().chars().filter(char::is_ascii_lowercase).collect();
            json!({
                "id": format!("big{k}"), "name": name, "domain": format!("{domain}.com"),
                "icp": if bank { "Bank procurement" } else { "Hospital legal teams" },
                "fit": 40 + ((k * 37) % 58), "size": format!("{} people", (3 + ((k * 13) % 40)) * 100),
            })
        })
        .collect()
}

struct Abm<'a> {
    f: &'a Fx,
    tk: &'a Tk,
}
impl<'a> Abm<'a> {
    fn accounts(&self) -> &'a [Value] {
        self.f.a("ACCOUNTS")
    }
    fn people(&self) -> &'a [Value] {
        self.f.a("PEOPLE")
    }
    fn roles(&self) -> &'a [Value] {
        self.f.a("ROLES")
    }
    fn people_at(&self, id: &Value) -> Vec<&'a Value> {
        self.people()
            .iter()
            .filter(|p| js::strict_eq(g(p, "account"), id))
            .collect()
    }
    /// `acct(id)`: the account, else the first.
    fn acct(&self, id: &Value) -> &'a Value {
        let a = find(self.accounts(), |a| js::strict_eq(g(a, "id"), id));
        if a.is_null() {
            at(self.accounts(), 0)
        } else {
            a
        }
    }
    fn missing_at(&self, id: &Value) -> Vec<Value> {
        let ppl = self.people_at(id);
        self.roles()
            .iter()
            .filter(|r| !ppl.iter().any(|p| js::strict_eq(g(p, "role"), r)))
            .cloned()
            .collect()
    }
    fn usd(x: f64) -> String {
        usd2(x)
    }
    /// ABM's tables: every row in one page from the first.
    fn table(&self, name: &str, noun: [&str; 2], columns: Vec<Value>, list: &[Value]) -> Value {
        let rows = rows_of(list);
        self.tk.page_of(
            table_summary(name, noun, json!(rows.len()), columns),
            rows,
            &NULL,
        )
    }
    fn group_table(&self, id: &Value, name: &str) -> Value {
        let ppl = self.people_at(id);
        let mut list: Vec<Value> = ppl
            .iter()
            .map(|p| json!({ "name": g(p, "name"), "title": g(p, "title"), "role": g(p, "role") }))
            .collect();
        for r in self.missing_at(id) {
            list.push(json!({ "name": "Not found yet", "title": "—", "role": r }));
        }
        self.table(
            name,
            ["person", "people"],
            vec![
                col("name", "Person", "person", 180, false),
                col("title", "Title", "text", 240, false),
                col("role", "Role", "pick", 150, false),
            ],
            &list,
        )
    }
    fn plays(&self) -> Vec<Value> {
        self.f
            .a("WHAT_WORKED")
            .iter()
            .map(|p| with(p, vec![]))
            .collect()
    }
    fn work(&self, variant: Option<&str>) -> Vec<Value> {
        let all = self.f.a("ABM_WORK");
        let not_needs = |w: &&Value| !is(g(w, "group"), "needs");
        let mut rows: Vec<Value> = if variant == Some("empty") {
            all.iter().filter(not_needs).cloned().collect()
        } else {
            all.to_vec()
        };
        if let Some(v) = variant.filter(|v| !v.is_empty()) {
            let ex = g(self.f.v("WORK_EXTRA"), v);
            if truthy(ex) {
                let ex = a(ex);
                let own_needs = ex.iter().any(|w| is(g(w, "group"), "needs"));
                rows = ex
                    .iter()
                    .cloned()
                    .chain(all.iter().filter(|w| !own_needs || not_needs(w)).cloned())
                    .collect();
            }
        }
        if variant == Some("huge") {
            rows = vec![
                json!({ "id": "h1", "group": "needs", "title": "15 accounts are Sales ready", "sub": "Marcus 8 · Priya 7", "primary": "Send all briefs" }),
                json!({ "id": "h2", "group": "needs", "title": "60 emails ready", "sub": "52 without flags · 8 flagged", "primary": "Approve 52" }),
            ];
            rows.extend(all.iter().cloned());
        }
        rows
    }
    fn groups(&self) -> Result<Vec<Value>, Crash> {
        let mut out = vec![];
        for acc in self.accounts() {
            let ppl = self.people_at(g(acc, "id"));
            if ppl.is_empty() {
                continue;
            }
            let roles = distinct(ppl.iter().map(|p| g(p, "role").clone()));
            let missing: Vec<Value> = self
                .roles()
                .iter()
                .filter(|r| !roles.iter().any(|x| js::strict_eq(x, r)))
                .cloned()
                .collect();
            let engaged: Vec<&&Value> = ppl.iter().filter(|p| truthy(g(p, "engaged"))).collect();
            let latest = match engaged.first() {
                Some(l) => {
                    json!({ "name": g(l, "name"), "what": first_part(g(l, "engaged"), " · ")? })
                }
                None => Value::Null,
            };
            out.push(obj(vec![
                ("id", def(g(acc, "id"))),
                ("name", def(g(acc, "name"))),
                ("domain", def(g(acc, "domain"))),
                ("found", Some(json!(ppl.len()))),
                ("engaged", Some(json!(engaged.len()))),
                ("missing", Some(json!(missing.len()))),
                ("rolesFound", Some(json!(roles.len()))),
                ("rolesTotal", Some(json!(self.roles().len()))),
                ("missingRoles", Some(Value::Array(missing.clone()))),
                ("latest", Some(latest)),
                (
                    "verified",
                    Some(json!(
                        ppl.iter().filter(|p| is(g(p, "email"), "verified")).count()
                    )),
                ),
                (
                    "findPrice",
                    Some(json!(Self::usd(missing.len() as f64 * PER_PERSON))),
                ),
            ]));
        }
        Ok(out)
    }
    fn play_accounts(&self, p: &Value) -> Vec<Value> {
        let ww = self.f.a("WHAT_WORKED");
        let i = find_index(ww, |x| js::strict_eq(g(x, "id"), g(p, "id")));
        let start = {
            let s = g(self.f.v("PLAY_SPOTS"), &i.to_string());
            if s.is_null() { 0.0 } else { n(s) }
        };
        let accs = self.accounts();
        let start_ix = if start.is_nan() { 0.0 } else { start };
        let mut list = slice(accs, start_ix, None);
        list.extend(slice(accs, 0.0, Some(start_ix)));
        let reached = g(p, "reached");
        let list = if reached.is_null() {
            list
        } else {
            slice(
                &list,
                0.0,
                Some({
                    let r = n(reached);
                    if r.is_nan() { 0.0 } else { r }
                }),
            )
        };
        let each = if truthy(reached) {
            js::round(n(g(p, "spend")) / n(reached))
        } else {
            0.0
        };
        let moved = n(g(p, "moved"));
        list.iter()
            .enumerate()
            .map(|(k, a)| {
                obj(vec![
                    ("id", def(g(a, "id"))),
                    ("name", def(g(a, "name"))),
                    ("tier", def(g(a, "tier"))),
                    ("stage", def(g(a, "stage"))),
                    ("moved", Some(json!((k as f64) < moved))),
                    ("spend", Some(jn(each))),
                ])
            })
            .collect()
    }
    fn group_count(rows: &[Value], grp: &str) -> usize {
        count(rows, |w| is(g(w, "group"), grp))
    }
    /// `Math.max(1, x)` (NaN stays NaN).
    fn max1(x: f64) -> f64 {
        if x.is_nan() { x } else { x.max(1.0) }
    }

    fn view(&self, id: &str, params: &Value) -> Option<Out> {
        let f = self.f;
        let accounts = self.accounts();
        let page = |s: Value, rows: Vec<Value>| Ok(self.tk.page(s, rows));
        Some(match id {
            "abm.home" => {
                let w = f.a("ABM_WORK");
                page(
                    obj(vec![
                        ("me", Some(with(f.v("ME"), vec![]))),
                        ("needs", Some(json!(Self::group_count(w, "needs")))),
                        ("running", Some(json!(Self::group_count(w, "running")))),
                        ("profile", def(f.v("ABM_PROFILE"))),
                    ]),
                    vec![],
                )
            }
            "abm.accounts" => {
                let rows: Vec<Value> = accounts
                    .iter()
                    .map(|a| {
                        with(
                            a,
                            vec![("missingRoles", Value::Array(self.missing_at(g(a, "id"))))],
                        )
                    })
                    .collect();
                let gaps: usize = accounts
                    .iter()
                    .map(|a| self.missing_at(g(a, "id")).len())
                    .sum();
                let st = |s: &str| count(&rows, |a| is(g(a, "stage"), s));
                page(
                    json!({
                        "total": rows.len(), "salesReady": st("Sales ready"), "opportunity": st("Opportunity"), "warmer": count(&rows, |a| n(g(a, "week")) > 0.0),
                        "byTier": ([1, 2, 3].iter().map(|t| json!({ "tier": t, "count": count(&rows, |a| js::strict_eq(g(a, "tier"), &json!(t))) })).collect::<Vec<_>>()),
                        "byStage": f.a("STAGES").iter().map(|s| json!({ "stage": s, "count": count(&rows, |a| js::strict_eq(g(a, "stage"), s)) })).collect::<Vec<_>>(),
                        "gaps": gaps, "gapAccounts": count(accounts, |a| !self.missing_at(g(a, "id")).is_empty()),
                        "findPrice": "$0.76", "findGapsPrice": Self::usd(gaps as f64 * PER_PERSON), "findAllPrice": Self::usd(rows.len() as f64 * PER_PERSON),
                    }),
                    rows,
                )
            }
            "abm.people" => {
                let ppl = self.people();
                page(
                    json!({ "total": ppl.len(), "byRole": self.roles().iter().map(|r| json!({ "role": r, "count": count(ppl, |p| js::strict_eq(g(p, "role"), r)) })).collect::<Vec<_>>() }),
                    ppl.to_vec(),
                )
            }
            "abm.willow" => {
                let w = f.a("WILLOW");
                let by: Vec<Value> = ["Finance", "Legal", "Cardiology", "IT"]
                    .iter()
                    .map(|d| {
                        let ps: Vec<Value> = w.iter().filter(|p| is(g(p, "division"), d)).cloned().collect();
                        let roles = distinct(ps.iter().filter(|p| truthy(g(p, "picked"))).map(|p| g(p, "role").clone())).len();
                        json!({ "division": d, "people": ps.len(), "roles": roles, "picked": count(&ps, |p| truthy(g(p, "picked"))), "engaged": count(&ps, |p| truthy(g(p, "engaged"))) })
                    })
                    .collect();
                page(
                    json!({ "total": w.len(), "picked": count(w, |p| truthy(g(p, "picked"))), "byDivision": by }),
                    w.to_vec(),
                )
            }
            "abm.signals" => page(
                json!({ "total": f.a("SIGNALS").len() }),
                f.a("SIGNALS").to_vec(),
            ),
            "abm.stageChanges" => page(
                json!({ "total": f.a("CHANGES").len() }),
                f.a("CHANGES").to_vec(),
            ),
            "abm.work" => {
                // A name every JavaScript object has (toString…) is an unknown variant here: the app crashed on it.
                let rows = self.work(g(params, "variant").as_str());
                let c = |grp| Self::group_count(&rows, grp);
                page(
                    json!({ "needs": c("needs"), "running": c("running"), "waiting": c("waiting"), "scheduled": c("scheduled"), "done": c("done") }),
                    rows,
                )
            }
            "abm.needs" => {
                let mine: Vec<Value> = f
                    .a("ABM_WORK")
                    .iter()
                    .filter(|w| is(g(w, "group"), "needs"))
                    .map(|w| {
                        obj(vec![
                            ("id", def(g(w, "id"))),
                            ("title", def(g(w, "title"))),
                            ("sub", def(g(w, "sub"))),
                            ("primary", Some(or(g(w, "primary"), &json!("Open")).clone())),
                            ("price", def(g(w, "price"))),
                            ("go", def(g(w, "state"))),
                        ])
                    })
                    .collect();
                let total = mine.len();
                let mut rows = mine;
                for e in f.a("NEEDS_EXTRA") {
                    let ea = a(e);
                    let mut m = serde_json::Map::new();
                    m.insert("id".into(), at(ea, 0).clone());
                    if let Value::Object(x) = at(ea, 1) {
                        for (k, v) in x {
                            m.insert(k.clone(), v.clone());
                        }
                    }
                    if m.get("id").is_some_and(Value::is_null) {
                        m.shift_remove("id");
                    }
                    rows.push(Value::Object(m));
                }
                page(json!({ "total": total }), rows)
            }
            "abm.plays" => {
                let rows = self.plays();
                let mut paid: Vec<&Value> = rows.iter().filter(|p| truthy(g(p, "spend"))).collect();
                paid.sort_by(|x, y| {
                    (n(g(x, "per")) - n(g(y, "per")))
                        .partial_cmp(&0.0)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                let cheapest = match paid.first() {
                    Some(b) => json!(
                        text(g(b, "play"), "toLowerCase")
                            .map(str::to_lowercase)
                            .unwrap_or_default()
                    ),
                    None => Value::Null,
                };
                page(
                    json!({ "plays": rows.len(), "moved": jn(sum(&rows, |p| n(g(p, "moved")))), "spend": jn(sum(&rows, |p| n(g(p, "spend")))), "cheapest": cheapest }),
                    rows,
                )
            }
            "abm.buyingGroups" => (|| {
                let rows = self.groups()?;
                let missing = sum(&rows, |g| n(&g["missing"]));
                Ok(self.tk.page(
                    json!({
                        "groups": rows.len(), "people": jn(sum(&rows, |g| n(&g["found"]))), "engaged": jn(sum(&rows, |g| n(&g["engaged"]))),
                        "missing": jn(missing), "findPrice": Self::usd(missing * PER_PERSON),
                    }),
                    rows,
                ))
            })(),
            "abm.results" => {
                // A new company has no weeks yet: zeros, never a division by nothing.
                let eng = f.a("ENGAGEMENT");
                let none = json!({ "target": 0, "others": 0 });
                let pick = |k: usize| {
                    let v = from_end(eng, k);
                    if v.is_null() { none.clone() } else { v.clone() }
                };
                let (prev, last) = (pick(2), pick(1));
                let pct = |x: f64, y: f64| {
                    if y != 0.0 && !y.is_nan() {
                        jn(js::round(((x - y) / y) * 100.0))
                    } else {
                        json!(0)
                    }
                };
                let lt = n(g(&last, "target"));
                let ww = f.a("WHAT_WORKED");
                let sp = f.a("SPEND_ROWS");
                page(
                    obj(vec![
                        ("worked", Some(Value::Array(self.plays()))),
                        ("last", def(g(&last, "target"))),
                        ("change", Some(pct(lt, n(g(&prev, "target"))))),
                        ("lift", Some(pct(lt, n(g(&last, "others"))))),
                        ("moved", Some(jn(sum(ww, |p| n(g(p, "moved")))))),
                        ("plays", Some(json!(ww.len()))),
                        (
                            "salesReady",
                            Some(json!(count(accounts, |a| is(g(a, "stage"), "Sales ready")))),
                        ),
                        (
                            "opportunity",
                            Some(json!(count(accounts, |a| is(g(a, "stage"), "Opportunity")))),
                        ),
                        ("spent", Some(jn(sum(sp, |r| n(g(r, "spent")))))),
                        ("committed", Some(jn(sum(sp, |r| n(g(r, "committed")))))),
                        ("signals", Some(json!(f.a("SIGNALS").len()))),
                    ]),
                    eng.to_vec(),
                )
            }
            "abm.spend" => {
                let sp = f.a("SPEND_ROWS");
                page(
                    json!({ "spent": jn(sum(sp, |r| n(g(r, "spent")))), "committed": jn(sum(sp, |r| n(g(r, "committed")))) }),
                    sp.to_vec(),
                )
            }
            "abm.icps" => {
                let icps = f.a("ICPS");
                let rows = icps
                    .iter()
                    .map(|i| {
                        let samples: Vec<Value> = accounts
                            .iter()
                            .filter(|a| js::strict_eq(g(a, "icp"), g(i, "name")))
                            .take(10)
                            .map(|a| g(a, "name").clone())
                            .collect();
                        with(i, vec![("samples", Value::Array(samples))])
                    })
                    .collect();
                page(json!({ "total": icps.len() }), rows)
            }
            "abm.candidates" => {
                let cands = f.a("CANDS");
                let rows: Vec<Value> = match g(params, "variant").as_str() {
                    Some("huge") => big_list(50, 0)
                        .into_iter()
                        .map(|b| json!({ "id": b["id"], "name": b["name"], "domain": b["domain"], "icp": b["icp"], "fit": b["fit"], "why": b["size"], "signals": "—" }))
                        .collect(),
                    Some("live") => cands.iter().take(18).cloned().collect(),
                    _ => cands.to_vec(),
                };
                let kept = cands
                    .iter()
                    .filter(|c| !truthy(g(c, "flag")))
                    .take(21)
                    .count();
                page(json!({ "total": rows.len(), "kept": kept }), rows)
            }
            "abm.adLibrary" => page(
                json!({ "total": f.a("AD_LIBRARY").len() }),
                f.a("AD_LIBRARY").to_vec(),
            ),
            "abm.ourAds" => page(
                json!({ "total": f.a("FERNWAY_ADS").len() }),
                f.a("FERNWAY_ADS").to_vec(),
            ),
            "abm.adsByAccount" => (|| {
                let list = f.a("ADS_BY_ACCOUNT");
                let mut rows = vec![];
                for r in list {
                    let name = p(self.acct(g(r, "id")), "name")?.clone();
                    let mut m = with(r, vec![]);
                    if let Some(m) = m.as_object_mut() {
                        if name.is_null() {
                            m.shift_remove("name");
                        } else {
                            m.insert("name".into(), name);
                        }
                    }
                    rows.push(m);
                }
                Ok(self.tk.page(json!({ "total": list.len() }), rows))
            })(),
            "abm.tailored" => {
                let list = f.a("TAILORED");
                page(
                    json!({ "total": list.len() }),
                    list.iter()
                        .map(|x| json!({ "fact": at(a(x), 0), "source": at(a(x), 1) }))
                        .collect(),
                )
            }
            "abm.scoring" => page(
                json!({
                    "rules": f.a("STAGE_RULES").iter().map(|x| json!({ "stage": at(a(x), 0), "rule": at(a(x), 1) })).collect::<Vec<_>>(),
                    "versions": f.a("VERSIONS").iter().map(|x| json!({ "v": at(a(x), 0), "what": at(a(x), 1), "by": at(a(x), 2) })).collect::<Vec<_>>(),
                }),
                f.a("POINTS").to_vec(),
            ),
            "abm.connections" => {
                let c = f.a("ABM_CONNECTIONS");
                page(
                    json!({ "total": c.len(), "on": count(c, |x| is(g(x, "state"), "on")) }),
                    c.iter().map(|x| with(x, vec![])).collect(),
                )
            }
            _ => return None,
        })
    }

    fn thing(&self, kind: &str, id: &str) -> Option<Out> {
        let f = self.f;
        let idv = Value::String(id.to_owned());
        Some(match kind {
            "abm.play" => (|| {
                let plays = self.plays();
                let p0 = find(&plays, |x| js::strict_eq(g(x, "id"), &idv));
                let pl = if p0.is_null() { at(&plays, 0) } else { p0 };
                if pl.is_null() {
                    // No plays at all: the app crashes; we answer 404.
                    return Err(Fail::NotFound("That play isn't in ABM".into()));
                }
                let by = f.v("PLAY_STEPS_BY_CHANNEL");
                let steps = {
                    let s = g(by, &t(p(pl, "channel")?));
                    if s.is_null() {
                        g(by, "LinkedIn Ads")
                    } else {
                        s
                    }
                };
                let reached = Self::max1(n(g(pl, "reached")));
                Ok(self.tk.page(
                    obj(vec![
                        ("play", Some(pl.clone())),
                        ("steps", def(steps)),
                        (
                            "movedShare",
                            Some(jn(js::round((n(g(pl, "moved")) / reached) * 100.0))),
                        ),
                        (
                            "perReached",
                            Some(jn(js::round(n(g(pl, "spend")) / reached))),
                        ),
                    ]),
                    self.play_accounts(pl),
                ))
            })(),
            "abm.group" => (|| {
                let a0 = find(self.accounts(), |x| js::strict_eq(g(x, "id"), &idv));
                let acc = if a0.is_null() {
                    at(self.accounts(), 0)
                } else {
                    a0
                };
                if acc.is_null() {
                    // No accounts at all: the app crashes; we answer 404.
                    return Err(Fail::NotFound("That account isn't in ABM".into()));
                }
                let ppl = self.people_at(p(acc, "id")?);
                let roles = distinct(ppl.iter().map(|p| g(p, "role").clone()));
                let missing: Vec<Value> = self
                    .roles()
                    .iter()
                    .filter(|r| !roles.iter().any(|x| js::strict_eq(x, r)))
                    .cloned()
                    .collect();
                Ok(self.tk.page(
                    json!({
                        "account": acc, "people": ppl.len(), "rolesFound": roles.len(), "rolesTotal": self.roles().len(), "missing": missing,
                        "engaged": ppl.iter().filter(|p| truthy(g(p, "engaged"))).count(),
                        "verified": ppl.iter().filter(|p| is(g(p, "email"), "verified")).count(),
                        "touched": ppl.iter().filter(|p| !is(g(p, "touch"), "—")).count(),
                        "findPrice": Self::usd(missing.len() as f64 * PER_PERSON),
                    }),
                    ppl.into_iter().cloned().collect(),
                ))
            })(),
            _ => return None,
        })
    }

    fn list(&self, id: &str, q: &Value) -> Option<Out> {
        let params = g(q, "params");
        Some(match id {
            "abm.list.accounts" => {
                let tier = {
                    let x = n(g(params, "tier"));
                    if x.is_nan() || x == 0.0 {
                        None
                    } else {
                        Some(x)
                    }
                };
                let list: Vec<Value> = self
                    .accounts()
                    .iter()
                    .filter(|a| tier.is_none_or(|t| n(g(a, "tier")) == t && g(a, "tier").is_number()))
                    .map(|a| json!({ "name": g(a, "name"), "tier": format!("Tier {}", t(g(a, "tier"))), "stage": g(a, "stage"), "score": g(a, "score"), "owner": g(a, "owner") }))
                    .collect();
                let name = tier.map_or_else(
                    || "All target accounts".to_owned(),
                    |t| format!("Tier {} accounts", js::num_str(t)),
                );
                Ok(self.table(
                    &name,
                    ["account", "accounts"],
                    vec![
                        col("name", "Account", "text", 220, false),
                        col("tier", "Tier", "pick", 90, false),
                        col("stage", "Stage", "pick", 130, false),
                        col("score", "Score", "number", 90, true),
                        col("owner", "Owner", "person", 110, false),
                    ],
                    &list,
                ))
            }
            "abm.list.people" => (|| {
                let mut list = vec![];
                for p0 in self.people() {
                    let acc = p(self.acct(g(p0, "account")), "name")?;
                    list.push(json!({ "name": g(p0, "name"), "account": acc, "role": g(p0, "role"), "title": g(p0, "title") }));
                }
                Ok(self.table(
                    "Every buying group",
                    ["person", "people"],
                    vec![
                        col("name", "Person", "person", 180, false),
                        col("account", "Account", "text", 200, false),
                        col("role", "Role", "pick", 160, false),
                        col("title", "Title", "text", 220, false),
                    ],
                    &list,
                ))
            })(),
            "abm.list.group" => {
                let want = {
                    let x = g(params, "account");
                    if x.is_null() {
                        json!("brightwell")
                    } else {
                        json!(t(x))
                    }
                };
                let acc = self.acct(&want);
                Ok(if acc.is_null() {
                    self.group_table(&json!(""), "Buying group")
                } else {
                    self.group_table(g(acc, "id"), &format!("{} buying group", t(g(acc, "name"))))
                })
            }
            _ => return None,
        })
    }

    fn action(&self, id: &str, v: &Value) -> Option<Out> {
        Some(match id {
            "abm.tool.group" => (|| {
                let bw = json!("brightwell");
                let mut tp =
                    self.group_table(&bw, &format!("Buying group · {}", t(p(v, "account")?)));
                let k = self.people_at(&bw).len();
                if let Some(rows) = tp.get_mut("rows").and_then(Value::as_array_mut) {
                    rows.truncate(k);
                }
                if let Some(s) = tp.get_mut("summary").and_then(Value::as_object_mut) {
                    s.insert("total".into(), json!(k));
                }
                Ok(tp)
            })(),
            "abm.tool.research" => (|| {
                let acc = t(p(v, "account")?);
                let list = vec![
                    json!({ "what": "Hiring a Head of Procurement (posted Dec 2)", "source": "linkedin.com/jobs" }),
                    json!({ "what": "Opened 3 branches this quarter", "source": format!("{acc}/news") }),
                    json!({ "what": "Runs Coupa for purchasing", "source": "BuiltWith" }),
                ];
                Ok(self.table(
                    &format!("Research · {acc}"),
                    ["finding", "findings"],
                    vec![
                        col("what", "Finding", "text", 300, false),
                        col("source", "Source", "url", 220, false),
                    ],
                    &list,
                ))
            })(),
            "abm.tool.visits" => {
                let list: Vec<Value> = self
                    .accounts()
                    .iter()
                    .take(8)
                    .enumerate()
                    .map(|(i, a)| json!({ "name": g(a, "name"), "pages": 3 + i, "last": format!("Dec {}", 6 - (i % 5)) }))
                    .collect();
                Ok(self.table(
                    "Visiting companies",
                    ["company", "companies"],
                    vec![
                        col("name", "Company", "text", 220, false),
                        col("pages", "Pages", "number", 90, true),
                        col("last", "Last visit", "date", 120, false),
                    ],
                    &list,
                ))
            }
            _ => return None,
        })
    }
}

pub fn build(f: &Fx, tk: &Tk, kind: Kind, id: &str, arg: &Value) -> Option<Out> {
    let x = Abm { f, tk };
    match kind {
        Kind::Views => x.view(id, arg),
        Kind::Things => x.thing(id, &t(arg)),
        Kind::Lists => x.list(id, arg),
        Kind::Actions => x.action(id, arg),
    }
}
