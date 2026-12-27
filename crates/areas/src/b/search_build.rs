//! Search's views worked out from its data (the app's `lib/views/search.ts` buildSearch): the competitors, rankings,
//! AI answers, pages and plan screens, the tables behind them, a competitor's and a prompt's page, and the tools'
//! tables. Pure: the data comes in as [`SearchData`], pages are made with the caller's version and time.
use crate::toolkit::js;
use serde_json::{Map, Value, json};

/// The company's Search data in the record shapes the builders read (each list is the records' docs, in order).
#[derive(Debug, Clone, Default)]
pub struct SearchData {
    pub site: String,
    /// `{ domain, name, dr, traffic, keywords, pages, links, read, gaps, watch, failed?, ads, ai }`.
    pub competitors: Vec<Value>,
    pub changes: Vec<Value>,
    pub comp_keywords: Vec<Value>,
    pub comp_pages: Vec<Value>,
    pub comp_links: Vec<Value>,
    pub comp_structure: Vec<Value>,
    pub comp_ads: Vec<Value>,
    pub prompts: Vec<Value>,
    pub prompt_suggestions: Value,
    pub answers: Vec<Value>,
    pub fanout: Vec<Value>,
    pub named_weeks: Vec<Value>,
    pub tracked: Vec<Value>,
    pub kw_research: Vec<Value>,
    pub clicks_weeks: Vec<Value>,
    pub queries: Vec<Value>,
    pub rank_pages: Vec<Value>,
    pub bands: Vec<Value>,
    pub goal: Value,
    pub bing: Value,
    pub audit: Vec<Value>,
    pub pages_on_site: Value,
    pub plan: Vec<Value>,
    pub serp: Vec<Value>,
    pub cannibal: Vec<Value>,
}

/// Makes a page: `{ version, summary, rows, nextCursor, updatedAt }` with the caller's version and time.
pub struct Pager {
    pub version: i64,
    pub updated_at: String,
}
impl Pager {
    pub fn page(&self, summary: Value, rows: Vec<Value>, next: Option<String>) -> Value {
        json!({ "version": self.version, "summary": summary, "rows": rows, "nextCursor": next, "updatedAt": self.updated_at })
    }
    /// One page of `all` from the cursor (`Number(cursor ?? 0) || 0`), PAGE rows.
    pub fn page_of(&self, summary: Value, all: Vec<Value>, cursor: Option<&str>) -> Value {
        let from = cursor.map_or(0., |c| {
            let n = js::to_number(&Value::String(c.into()));
            if n.is_nan() { 0. } else { n }
        });
        let len = all.len() as f64;
        let rows = js_slice(&all, from, from + super::PAGE as f64);
        let next =
            (from + (super::PAGE as f64) < len).then(|| js::num_str(from + super::PAGE as f64));
        self.page(summary, rows, next)
    }
}

/// `list.slice(start, end)` with JS's rules (fractions cut, negatives from the end).
fn js_slice(all: &[Value], start: f64, end: f64) -> Vec<Value> {
    let len = all.len() as f64;
    let at = |x: f64| {
        let x = if x.is_infinite() { x } else { x.trunc() };
        if x < 0. {
            (len + x).max(0.)
        } else {
            x.min(len)
        }
    };
    let (s, e) = (at(start), at(end));
    if e <= s {
        return vec![];
    }
    all[s as usize..e as usize].to_vec()
}

// ---- table helpers (columns travel with the data) --------------------------------------------------------------

/// A row before it becomes cells: keys in order, `None` = undefined (shown as "—").
type Obj = Vec<(String, Option<Value>)>;

fn set(o: &mut Obj, k: &str, v: Option<Value>) {
    match o.iter_mut().find(|(x, _)| x == k) {
        Some(slot) => slot.1 = v,
        None => o.push((k.to_owned(), v)),
    }
}
/// A record's doc as a row (every key it has).
fn obj_of(doc: &Value) -> Obj {
    doc.as_object()
        .map(|m| {
            m.iter()
                .map(|(k, v)| (k.clone(), Some(v.clone())))
                .collect()
        })
        .unwrap_or_default()
}
/// A doc's field; missing = undefined.
fn f(doc: &Value, k: &str) -> Option<Value> {
    doc.get(k).cloned()
}
fn fs(doc: &Value, k: &str) -> String {
    doc.get(k)
        .map(js::tpl)
        .unwrap_or_else(|| "undefined".into())
}
fn num(doc: &Value, k: &str) -> f64 {
    doc.get(k).map_or(f64::NAN, js::to_number)
}

/// `t(id, label, kind, width, num, extra)`.
fn t(id: &str, label: &str, kind: &str, width: u32, num: bool, extra: Value) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), json!(id));
    m.insert("label".into(), json!(label));
    m.insert("kind".into(), json!(kind));
    m.insert("width".into(), json!(width));
    m.insert("num".into(), json!(num));
    if let Value::Object(x) = extra {
        for (k, v) in x {
            m.insert(k, v);
        }
    }
    Value::Object(m)
}
fn tt(id: &str, label: &str, kind: &str, width: u32, num: bool) -> Value {
    t(id, label, kind, width, num, Value::Null)
}
/// `rowsOf`: `{ id, cells }`, each value as a string ("—" when undefined).
fn rows_of(list: Vec<Obj>) -> Vec<Value> {
    list.into_iter()
        .enumerate()
        .map(|(i, x)| {
            let id = x
                .iter()
                .find(|(k, _)| k == "id")
                .and_then(|(_, v)| v.clone())
                .filter(|v| !v.is_null())
                .map_or_else(|| format!("r{}", i + 1), |v| js::string(&v));
            let mut cells = Map::new();
            for (k, v) in x.into_iter().filter(|(k, _)| k != "id") {
                cells.insert(
                    k,
                    json!(v.map_or_else(|| "—".to_owned(), |v| js::string(&v))),
                );
            }
            json!({ "id": id, "cells": cells })
        })
        .collect()
}
/// A table: `{ summary: { name, noun, total, columns }, rows }`.
struct Part {
    summary: Value,
    rows: Vec<Value>,
}
fn part(
    name: &str,
    noun: [&str; 2],
    columns: Vec<Value>,
    rows: Vec<Value>,
    total: Option<Value>,
) -> Part {
    let total = total.unwrap_or_else(|| json!(rows.len()));
    Part {
        summary: json!({ "name": name, "noun": noun, "total": total, "columns": columns }),
        rows,
    }
}
impl Part {
    fn value(self) -> Value {
        json!({ "summary": self.summary, "rows": self.rows })
    }
}
fn plural(k: f64, one: &str) -> String {
    format!(
        "{} {}",
        js::num_str(k),
        if k == 1. {
            one.to_owned()
        } else {
            format!("{one}s")
        }
    )
}
/// `Number(cell) || 0`.
fn n(r: &Value, k: &str) -> f64 {
    let c = &r["cells"][k];
    let v = if c.is_object() {
        c["v"].clone()
    } else {
        c.clone()
    };
    let x = js::to_number(&v);
    if x.is_nan() { 0. } else { x }
}
fn cell(r: &Value, k: &str) -> String {
    match &r["cells"][k] {
        Value::Null => String::new(),
        v => js::string(v),
    }
}
pub const PER_SITE: f64 = 0.22;
fn money(x: f64) -> String {
    format!("${}", js::to_fixed(x, 2))
}
/// A competitor's own rows, else the shared ones (no domain).
fn mine<'a>(list: &'a [Value], domain: &str) -> Vec<&'a Value> {
    let own: Vec<&Value> = list
        .iter()
        .filter(|x| x["domain"].as_str() == Some(domain))
        .collect();
    if own.is_empty() {
        list.iter().filter(|x| !js::truthy(&x["domain"])).collect()
    } else {
        own
    }
}
fn without(doc: &Value, k: &str) -> Obj {
    obj_of(doc).into_iter().filter(|(x, _)| x != k).collect()
}
fn locale_of(v: Option<&Value>) -> String {
    js::locale(v.map_or(0., js::to_number))
}
/// `x > 0 ? `+${x}` : x` (a string compares as its number).
fn signed(v: Option<Value>) -> Option<Value> {
    match v {
        Some(x) if js::to_number(&x) > 0. => Some(json!(format!("+{}", js::string(&x)))),
        other => other,
    }
}
fn join(v: &Value, sep: &str) -> String {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|x| {
                    if x.is_null() {
                        String::new()
                    } else {
                        js::string(x)
                    }
                })
                .collect::<Vec<_>>()
                .join(sep)
        })
        .unwrap_or_default()
}

/// Search's screens over one company's data.
pub struct Build<'a> {
    pub d: &'a SearchData,
    pub p: &'a Pager,
}

impl Build<'_> {
    fn table_page(&self, p: Part) -> Value {
        self.p.page(p.summary, p.rows, None)
    }

    // ---- competitors
    fn competitor_rows(&self) -> Vec<Value> {
        let d = self.d;
        d.competitors
            .iter()
            .map(|c| {
                let ch: Vec<&Value> = d.changes.iter().filter(|x| js::strict_eq(&x["site"], &c["domain"])).collect();
                let latest = ch.first().map_or(Value::Null, |l| {
                    let mut m = Map::new();
                    for k in ["kind", "title", "when"] {
                        if let Some(v) = l.get(k) {
                            m.insert(k.into(), v.clone());
                        }
                    }
                    Value::Object(m)
                });
                json!({
                    "domain": c["domain"], "name": c["name"], "dr": c["dr"], "traffic": c["traffic"], "keywords": c["keywords"],
                    "pages": c["pages"], "links": c["links"], "gaps": c["gaps"], "watch": c["watch"], "failed": js::truthy(&c["failed"]),
                    "read": c["read"], "ads": c["ads"], "ai": c["ai"], "prompts": d.prompts.len(),
                    "newPages": ch.iter().filter(|x| x["kind"] == "new").count(), "latestChange": latest,
                })
            })
            .collect()
    }
    fn competitors_table(&self) -> Part {
        let cols = vec![
            t(
                "name",
                "Competitor",
                "text",
                170,
                false,
                json!({ "frozen": true }),
            ),
            t(
                "watch",
                "Watched",
                "pick",
                100,
                false,
                json!({ "options": ["Yes", "No"] }),
            ),
            tt("dr", "DR", "number", 60, true),
            tt("traffic", "Traffic a month", "number", 130, true),
            tt("keywords", "Keywords", "number", 100, true),
            tt("gaps", "Gaps for you", "number", 110, true),
            tt("read", "Read", "date", 80, false),
        ];
        let rows = self
            .d
            .competitors
            .iter()
            .map(|c| {
                vec![
                    ("id".into(), f(c, "domain")),
                    ("name".into(), f(c, "name")),
                    (
                        "watch".into(),
                        Some(json!(if js::truthy(&c["watch"]) { "Yes" } else { "No" })),
                    ),
                    ("dr".into(), f(c, "dr")),
                    ("traffic".into(), Some(json!(locale_of(c.get("traffic"))))),
                    ("keywords".into(), Some(json!(locale_of(c.get("keywords"))))),
                    ("gaps".into(), f(c, "gaps")),
                    (
                        "read".into(),
                        if js::truthy(&c["failed"]) {
                            Some(json!("Failed"))
                        } else {
                            f(c, "read")
                        },
                    ),
                ]
            })
            .collect();
        part(
            "Competitors",
            ["competitor", "competitors"],
            cols,
            rows_of(rows),
            None,
        )
    }

    // ---- AI prompts
    fn topics(&self) -> Vec<Value> {
        let mut out: Vec<Value> = vec![];
        for p in &self.d.prompts {
            let tp = p["topic"].clone();
            if !out.iter().any(|x| x == &tp) {
                out.push(tp);
            }
        }
        out
    }
    fn fanout_of(&self, id: &Value) -> Vec<&Value> {
        self.d
            .fanout
            .iter()
            .filter(|f| !js::truthy(&f["prompt"]) || js::strict_eq(&f["prompt"], id))
            .collect()
    }
    fn prompts_table(&self) -> Part {
        let cols = vec![
            t("p", "Prompt", "text", 360, false, json!({ "frozen": true })),
            t(
                "topic",
                "Topic",
                "pick",
                150,
                false,
                json!({ "options": self.topics() }),
            ),
            tt("chatgpt", "ChatGPT", "text", 140, false),
            tt("gemini", "Gemini", "text", 140, false),
            tt("overview", "AI Overview", "text", 130, false),
            tt("vol", "Volatility", "text", 130, false),
            tt("searches", "Searches", "number", 100, true),
        ];
        let rows = self
            .d
            .prompts
            .iter()
            .map(|x| {
                let mut o = obj_of(x);
                set(
                    &mut o,
                    "searches",
                    Some(json!(self.fanout_of(&x["id"]).len())),
                );
                o
            })
            .collect();
        part(
            "AI prompts",
            ["prompt", "prompts"],
            cols,
            rows_of(rows),
            None,
        )
    }

    // ---- tracked keywords
    fn is_tracked(&self, kw: &str) -> bool {
        let want = js::trim(kw).to_lowercase();
        self.d
            .tracked
            .iter()
            .any(|x| fs(x, "kw").to_lowercase() == want)
    }
    fn tracked_table(&self) -> Part {
        let cols = vec![
            t(
                "kw",
                "Keyword",
                "text",
                260,
                false,
                json!({ "frozen": true }),
            ),
            tt("pos", "Position", "number", 90, true),
            tt("change", "Change (week)", "number", 120, true),
            tt("best", "Best", "number", 70, true),
            tt("spark", "8 weeks", "text", 110, false),
            tt("sv", "SV", "number", 80, true),
            tt("page", "Your page", "url", 240, false),
            tt("serp", "SERP features", "text", 220, false),
            t(
                "country",
                "Country",
                "pick",
                140,
                false,
                json!({ "options": ["United States", "United Kingdom", "Canada"] }),
            ),
        ];
        let rows = self
            .d
            .tracked
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let pos = match x.get("pos") {
                    Some(Value::Number(p)) => Some(js::jnum(js::round(p.as_f64().unwrap_or(0.)))),
                    Some(Value::Null) | None => Some(json!("Monday")),
                    Some(v) => Some(v.clone()),
                };
                let change = signed(f(x, "change"));
                let or_dash = |k: &str| match x.get(k) {
                    Some(v) if js::truthy(v) => Some(v.clone()),
                    _ => Some(json!("—")),
                };
                vec![
                    ("id".into(), Some(json!(format!("t{i}")))),
                    ("kw".into(), f(x, "kw")),
                    ("pos".into(), pos),
                    ("change".into(), change),
                    ("best".into(), f(x, "best")),
                    ("spark".into(), or_dash("spark")),
                    ("sv".into(), or_dash("sv")),
                    ("page".into(), f(x, "page")),
                    ("serp".into(), f(x, "serp")),
                    ("country".into(), f(x, "country")),
                ]
            })
            .collect();
        part(
            "Tracked keywords",
            ["keyword", "keywords"],
            cols,
            rows_of(rows),
            None,
        )
    }
    fn suggestions(&self) -> Vec<Value> {
        self.d
            .kw_research
            .iter()
            .map(|r| r["keyword"].clone())
            .filter(|k| !self.is_tracked(&js::tpl(k)))
            .take(6)
            .collect()
    }

    // ---- competitor rankings, audit, plan
    fn comp_rankings_table(&self) -> Part {
        let d = self.d;
        let comps: Vec<&Value> = d
            .competitors
            .iter()
            .filter(|c| js::truthy(&c["watch"]))
            .collect();
        let shared: Vec<&Value> = d
            .comp_keywords
            .iter()
            .filter(|k| !js::truthy(&k["domain"]))
            .collect();
        let base: Vec<&Value> = if shared.is_empty() {
            let first = comps.first().map(|c| c["domain"].clone());
            d.comp_keywords
                .iter()
                .filter(|k| match &first {
                    Some(dm) => js::strict_eq(&k["domain"], dm),
                    None => k.get("domain").is_none(),
                })
                .collect()
        } else {
            shared
        };
        let pos = |kw: &Value, i: usize| -> Option<Value> {
            base.iter()
                .find(|x| js::strict_eq(&x["keyword"], kw))
                .map(|k| js::jnum((num(k, "them") + (i as f64) * 2. - 1.).max(1.)))
        };
        let mut cols = vec![
            t(
                "kw",
                "Keyword",
                "text",
                260,
                false,
                json!({ "frozen": true }),
            ),
            tt("sv", "SV", "number", 80, true),
            tt("you", "You", "number", 70, true),
        ];
        for c in &comps {
            cols.push(tt(
                &js::tpl(&c["domain"]),
                &js::tpl(&c["name"]),
                "number",
                110,
                true,
            ));
        }
        let rows = base
            .iter()
            .map(|k| {
                let mut o: Obj = vec![
                    ("id".into(), f(k, "id")),
                    ("kw".into(), f(k, "keyword")),
                    ("sv".into(), f(k, "sv")),
                    ("you".into(), f(k, "you")),
                ];
                for (i, c) in comps.iter().enumerate() {
                    set(&mut o, &js::tpl(&c["domain"]), pos(&k["keyword"], i));
                }
                o
            })
            .collect();
        part(
            "Competitor rankings",
            ["keyword", "keywords"],
            cols,
            rows_of(rows),
            None,
        )
    }
    fn audit_table(&self) -> Part {
        let cols = vec![
            t("url", "Page", "url", 260, false, json!({ "frozen": true })),
            tt("kw", "Keyword", "text", 200, false),
            tt("score", "Content Score", "number", 120, true),
            tt("target", "Target", "number", 80, true),
            tt("clicks", "Clicks (28 days)", "number", 130, true),
            tt("change", "Change", "number", 90, true),
            tt("pos", "Position", "number", 90, true),
            tt("fixes", "Fixes", "text", 380, false),
            t(
                "group",
                "Group",
                "pick",
                110,
                false,
                json!({ "options": ["Optimize", "Page 2", "Fine"] }),
            ),
        ];
        let rows = self
            .d
            .audit
            .iter()
            .map(|a| {
                let ch = a
                    .get("change")
                    .map_or_else(|| "undefined".into(), js::string);
                let plus = if num(a, "change") > 0. { "+" } else { "" };
                let fixes = a["fixes"].as_array().map_or(0, Vec::len);
                let group = match a["group"].as_str() {
                    Some("optimize") => Some(json!("Needs work")),
                    Some("page2") => Some(json!("Ranking on page 2")),
                    Some("fine") => Some(json!("Good as is")),
                    _ => None,
                };
                vec![
                    ("id".into(), f(a, "id")),
                    ("url".into(), f(a, "url")),
                    ("kw".into(), f(a, "kw")),
                    ("score".into(), f(a, "score")),
                    ("target".into(), f(a, "target")),
                    ("clicks".into(), f(a, "clicks")),
                    ("change".into(), Some(json!(format!("{plus}{ch}%")))),
                    ("pos".into(), f(a, "pos")),
                    (
                        "fixes".into(),
                        Some(json!(if fixes > 0 {
                            join(&a["fixes"], " · ")
                        } else {
                            "None".into()
                        })),
                    ),
                    ("group".into(), group),
                ]
            })
            .collect();
        let total = match &self.d.pages_on_site {
            Value::Null => json!(0),
            v => v.clone(),
        };
        part(
            "Content audit",
            ["page", "pages"],
            cols,
            rows_of(rows),
            Some(total),
        )
    }
    fn plan_table(&self) -> Part {
        let cols = vec![
            t(
                "title",
                "Page",
                "text",
                300,
                false,
                json!({ "frozen": true }),
            ),
            tt("kw", "Keyword", "text", 220, false),
            tt("stage", "Stage", "pick", 120, false),
            tt("due", "Due", "date", 100, false),
        ];
        let rows = self
            .d
            .plan
            .iter()
            .map(|x| {
                ["id", "title", "kw", "stage", "due"]
                    .iter()
                    .map(|k| ((*k).to_owned(), f(x, k)))
                    .collect()
            })
            .collect();
        part("Plan", ["page", "pages"], cols, rows_of(rows), None)
    }

    /// A competitor's page (`/api/t/search.competitor/<domain>`).
    pub fn competitor_thing(&self, domain: &str) -> Value {
        let d = self.d;
        let c = d
            .competitors
            .iter()
            .find(|x| x["domain"].as_str() == Some(domain));
        let cv = |k: &str| c.and_then(|c| c.get(k)).cloned();
        let name = cv("name").map_or_else(|| domain.to_owned(), |v| js::tpl(&v));
        let gaps = cv("gaps").map_or(0., |v| js::to_number(&v));
        let kws = mine(&d.comp_keywords, domain);
        let mut their: Vec<&Value> = kws
            .iter()
            .copied()
            .filter(|k| js::truthy(&k["you"]))
            .collect();
        their.extend(
            kws.iter()
                .copied()
                .filter(|k| !js::truthy(&k["you"]))
                .take(gaps.max(0.) as usize),
        );
        let panel = json!({ "panel": true });
        let keywords = part(
            &format!("{name} · keywords"),
            ["keyword", "keywords"],
            vec![
                t(
                    "kw",
                    "Keyword",
                    "text",
                    260,
                    false,
                    json!({ "frozen": true, "panel": true }),
                ),
                t("sv", "SV", "number", 80, true, panel.clone()),
                t("kd", "KD", "number", 60, true, panel.clone()),
                t("them", "Theirs", "number", 100, true, panel.clone()),
                t("you", "Yours", "number", 80, true, panel),
                tt("url", "Their page", "url", 240, false),
                tt("intent", "Buying stage", "pick", 140, false),
            ],
            rows_of(
                their
                    .iter()
                    .map(|k| {
                        vec![
                            ("id".into(), f(k, "id")),
                            ("kw".into(), f(k, "keyword")),
                            ("sv".into(), f(k, "sv")),
                            ("kd".into(), f(k, "kd")),
                            ("them".into(), f(k, "them")),
                            ("you".into(), f(k, "you")),
                            ("url".into(), f(k, "url")),
                            ("intent".into(), f(k, "intent")),
                        ]
                    })
                    .collect(),
            ),
            None,
        );
        let pg = mine(&d.comp_pages, domain);
        let links = mine(&d.comp_links, domain);
        let pages = part(
            &format!("{name} · pages"),
            ["page", "pages"],
            vec![
                t("url", "Page", "url", 280, false, json!({ "frozen": true })),
                tt("title", "Title", "text", 260, false),
                tt("traffic", "Traffic", "number", 100, true),
                tt("keywords", "Keywords", "number", 100, true),
                tt("top", "Top keyword", "text", 220, false),
            ],
            rows_of(pg.iter().map(|x| without(x, "domain")).collect()),
            None,
        );
        let backlinks = part(
            &format!("{name} · backlinks"),
            ["link", "links"],
            vec![
                t("from", "From", "url", 200, false, json!({ "frozen": true })),
                tt("dr", "DR", "number", 60, true),
                tt("anchor", "Anchor", "text", 220, false),
                tt("to", "To", "url", 240, false),
                tt("first", "First seen", "date", 110, false),
            ],
            rows_of(links.iter().map(|x| without(x, "domain")).collect()),
            Some(cv("links").unwrap_or(json!(4))),
        );
        let structure = part(
            &format!("{name} · structure"),
            ["folder", "folders"],
            vec![
                tt("folder", "Folder", "text", 180, false),
                tt("pages", "Pages", "number", 90, true),
                tt("traffic", "Traffic", "number", 110, true),
            ],
            rows_of(
                mine(&d.comp_structure, domain)
                    .iter()
                    .map(|x| without(x, "domain"))
                    .collect(),
            ),
            None,
        );
        let my_changes: Vec<&Value> = d
            .changes
            .iter()
            .filter(|x| x["site"].as_str() == Some(domain))
            .collect();
        let changes = part(
            &format!("{name} · changes"),
            ["change", "changes"],
            vec![
                tt("when", "When", "date", 90, false),
                tt("kind", "What", "pick", 100, false),
                tt("url", "Page", "url", 240, false),
                tt("what", "Change", "text", 380, false),
            ],
            rows_of(
                my_changes
                    .iter()
                    .map(|x| {
                        ["id", "when", "kind", "url", "what"]
                            .iter()
                            .map(|k| ((*k).to_owned(), f(x, k)))
                            .collect()
                    })
                    .collect(),
            ),
            None,
        );
        let ad_rows: Vec<Obj> = mine(&d.comp_ads, domain)
            .iter()
            .map(|x| {
                let mut o = without(x, "domain");
                set(
                    &mut o,
                    "text",
                    Some(json!(fs(x, "text").replace("{name}", &name))),
                );
                set(
                    &mut o,
                    "lp",
                    Some(json!(fs(x, "lp").replace("{domain}", domain))),
                );
                o
            })
            .collect();
        let ads_max = cv("ads").map_or(3., |v| js::to_number(&v)).max(0.) as usize;
        let ads = part(
            &format!("{name} · ads"),
            ["ad", "ads"],
            vec![
                tt("where", "Where", "pick", 120, false),
                tt("kw", "Keyword or audience", "text", 220, false),
                tt("text", "Ad", "text", 360, false),
                tt("lp", "Landing page", "url", 220, false),
            ],
            rows_of(ad_rows.into_iter().take(ads_max).collect()),
            None,
        );
        let ai_n = cv("ai").map_or(0., |v| js::to_number(&v));
        let ai = part(
            &format!("{name} · AI answers"),
            ["prompt", "prompts"],
            vec![
                t("p", "Prompt", "text", 340, false, json!({ "frozen": true })),
                tt("chatgpt", "ChatGPT", "text", 120, false),
                tt("gemini", "Gemini", "text", 120, false),
                tt("overview", "AI Overview", "text", 120, false),
            ],
            rows_of(
                d.prompts
                    .iter()
                    .enumerate()
                    .map(|(i, q)| {
                        let i = i as f64;
                        vec![
                            ("id".into(), f(q, "id")),
                            ("p".into(), f(q, "p")),
                            (
                                "chatgpt".into(),
                                Some(json!(if i < ai_n { "Named" } else { "Not named" })),
                            ),
                            (
                                "gemini".into(),
                                Some(json!(if i < ai_n - 1. { "Named" } else { "Not named" })),
                            ),
                            (
                                "overview".into(),
                                Some(json!(if i == 0. && ai_n > 0. {
                                    "Cited"
                                } else {
                                    "Not named"
                                })),
                            ),
                        ]
                    })
                    .collect(),
            ),
            None,
        );
        let gaps_kw: Vec<&&Value> = their.iter().filter(|k| !js::truthy(&k["you"])).collect();
        let fresh: Vec<&&Value> = my_changes.iter().filter(|x| x["kind"] == "new").collect();
        let named: Vec<&Value> = ai
            .rows
            .iter()
            .filter(|r| {
                ["chatgpt", "gemini", "overview"]
                    .iter()
                    .any(|k| !cell(r, k).contains("Not named"))
            })
            .collect();
        let line = |id: Value, text: String, value: Option<String>| {
            let mut m = Map::new();
            if !id.is_null() {
                m.insert("id".into(), id);
            }
            m.insert("text".into(), json!(text));
            if let Some(v) = value {
                m.insert("value".into(), json!(v));
            }
            Value::Object(m)
        };
        let kw_lines: Vec<Value> = their
            .iter()
            .take(3)
            .map(|k| {
                let you = if js::truthy(&k["you"]) {
                    format!(" · you #{}", js::tpl(&k["you"]))
                } else {
                    " · you don't rank".into()
                };
                line(
                    k["id"].clone(),
                    fs(k, "keyword"),
                    Some(format!("#{}{you}", fs(k, "them"))),
                )
            })
            .collect();
        let kw_note = if gaps_kw.is_empty() {
            Value::Null
        } else {
            let first: Vec<String> = gaps_kw.iter().take(3).map(|k| fs(k, "keyword")).collect();
            let more = if gaps_kw.len() > 3 {
                format!(" and {} more", gaps_kw.len() - 3)
            } else {
                String::new()
            };
            json!(format!("Gaps: {}{more}", first.join(", ")))
        };
        let page_lines: Vec<Value> = if fresh.is_empty() {
            pg.iter()
                .take(2)
                .map(|x| {
                    line(
                        x["id"].clone(),
                        fs(x, "title"),
                        Some(format!("{} a month", locale_of(x.get("traffic")))),
                    )
                })
                .collect()
        } else {
            fresh
                .iter()
                .take(2)
                .map(|x| line(x["id"].clone(), fs(x, "title"), Some(fs(x, "when"))))
                .collect()
        };
        let sections = json!({
            "keywords": { "count": format!("{} · {} for you", locale_of(cv("keywords").as_ref()), plural(gaps, "gap")), "lines": kw_lines, "note": kw_note },
            "pages": { "count": format!("{} · {} new this week", locale_of(cv("pages").as_ref()), fresh.len()), "lines": page_lines },
            "changes": {
                "count": my_changes.first().map_or_else(|| "none since the last read".to_owned(), |x| format!("latest {}", fs(x, "when"))),
                "lines": my_changes.iter().take(2).map(|x| line(x["id"].clone(), fs(x, "what"), Some(fs(x, "when")))).collect::<Vec<_>>(),
            },
            "ads": {
                "count": if ads.rows.is_empty() { "none running".to_owned() } else { format!("{} running", ads.rows.len()) },
                "lines": ads.rows.iter().take(2).map(|r| line(r["id"].clone(), js::tpl(&r["cells"]["text"]), Some(js::tpl(&r["cells"]["where"])))).collect::<Vec<_>>(),
            },
            "ai": {
                "count": format!("named in {} of {}", named.len(), ai.rows.len()),
                "lines": named.iter().take(2).map(|r| line(r["id"].clone(), js::tpl(&r["cells"]["p"]), None)).collect::<Vec<_>>(),
            },
            "backlinks": {
                "count": format!("{} · DR {}", locale_of(cv("links").as_ref()), cv("dr").map_or_else(|| "—".into(), |v| if v.is_null() { "—".into() } else { js::string(&v) })),
                "lines": links.iter().take(2).map(|l| line(l["id"].clone(), fs(l, "from"), Some(fs(l, "first")))).collect::<Vec<_>>(),
            },
        });
        let read = cv("read").filter(|v| !v.is_null()).unwrap_or(Value::Null);
        self.p.page(
            json!({
                "name": name, "domain": domain, "read": read, "sections": sections,
                "tabs": { "keywords": keywords.value(), "pages": pages.value(), "changes": changes.value(), "ads": ads.value(), "ai": ai.value(), "backlinks": backlinks.value(), "structure": structure.value() },
            }),
            vec![],
            None,
        )
    }

    /// An AI prompt's page (`/api/t/search.prompt/<id>`); None when there are no prompts at all (the app fails).
    pub fn prompt_thing(&self, id: &str) -> Option<Value> {
        let d = self.d;
        let q = d
            .prompts
            .iter()
            .find(|x| x["id"].as_str() == Some(id))
            .or_else(|| d.prompts.first())?;
        let qp = fs(q, "p");
        let fanout = part(
            "Searches the AI ran",
            ["search", "searches"],
            vec![
                tt("engine", "Engine", "pick", 130, false),
                tt("q", "Search it ran", "text", 340, false),
                tt("top", "Top result", "url", 220, false),
            ],
            rows_of(
                self.fanout_of(&q["id"])
                    .iter()
                    .map(|f| {
                        let mut o = without(f, "prompt");
                        let qv = if f["q"] == "{prompt}" {
                            Some(json!(qp.to_lowercase()))
                        } else {
                            f.get("q").cloned()
                        };
                        set(&mut o, "q", qv);
                        o
                    })
                    .collect(),
            ),
            None,
        );
        let wk = |w: &str, a: Option<Value>, b: Option<Value>, c: Option<Value>| -> Obj {
            vec![
                ("week".into(), Some(json!(w))),
                ("chatgpt".into(), a),
                ("gemini".into(), b),
                ("overview".into(), c),
            ]
        };
        let s = |x: &str| Some(json!(x));
        let volatility = part(
            "Volatility",
            ["week", "weeks"],
            vec![
                tt("week", "Week", "text", 120, false),
                tt("chatgpt", "ChatGPT", "text", 140, false),
                tt("gemini", "Gemini", "text", 140, false),
                tt("overview", "AI Overview", "text", 130, false),
            ],
            rows_of(vec![
                wk("Dec 1", f(q, "chatgpt"), f(q, "gemini"), f(q, "overview")),
                wk(
                    "Nov 24",
                    s("Named · 1 of 3"),
                    f(q, "gemini"),
                    s("Not named"),
                ),
                wk(
                    "Nov 17",
                    s("Not named"),
                    s("Named · 1 of 3"),
                    s("Not named"),
                ),
                wk("Nov 10", s("Not named"), s("Not named"), s("Not named")),
            ]),
            None,
        );
        let own: Vec<&Value> = d
            .answers
            .iter()
            .filter(|a| js::strict_eq(&a["prompt"], &q["id"]))
            .collect();
        let ans: Vec<&Value> = if own.is_empty() {
            d.answers
                .iter()
                .filter(|a| !js::truthy(&a["prompt"]))
                .collect()
        } else {
            own
        };
        let answers: Vec<Value> = ans
            .iter()
            .map(|a| {
                let mut m = Map::new();
                if let Some(e) = a.get("engine") {
                    m.insert("engine".into(), e.clone());
                }
                m.insert(
                    "named".into(),
                    json!(if js::truthy(&a["named"]) { "Yes" } else { "No" }),
                );
                if let Some(r) = a.get("runs") {
                    m.insert("runs".into(), r.clone());
                }
                m.insert("brands".into(), json!(join(&a["brands"], ", ")));
                m.insert("cites".into(), json!(join(&a["cites"], ", ")));
                m.insert("quote".into(), json!(format!("“{}”", fs(a, "quote"))));
                Value::Object(m)
            })
            .collect();
        Some(self.p.page(
            json!({ "p": q["p"], "sub": format!("AI prompt · {} · {}", fs(q, "topic"), fs(q, "vol")), "answers": answers, "fanout": fanout.value(), "volatility": volatility.value() }),
            vec![],
            None,
        ))
    }

    /// One of Search's views by id.
    pub fn view(&self, id: &str) -> Option<Value> {
        let d = self.d;
        Some(match id {
            "search.competitors" => {
                let rows = self.competitor_rows();
                let watched = rows.iter().filter(|r| js::truthy(&r["watch"])).count();
                let tb = self.competitors_table();
                let gaps: f64 = rows.iter().map(|r| js::to_number(&r["gaps"])).sum();
                let read_on = rows
                    .iter()
                    .find(|r| r["failed"] != true)
                    .map_or(Value::Null, |r| r["read"].clone());
                self.p.page(
                    json!({ "watched": watched, "total": rows.len(), "gaps": js::jnum(gaps), "readOn": read_on, "readPrice": money(watched as f64 * PER_SITE), "readPerSite": money(PER_SITE), "table": tb.summary, "tableRows": tb.rows }),
                    rows,
                    None,
                )
            }
            "search.rankings" => {
                let tb = self.tracked_table();
                let rows = tb.rows;
                let ranked: Vec<&Value> = rows.iter().filter(|r| n(r, "pos") > 0.).collect();
                let top10 = ranked.iter().filter(|r| n(r, "pos") <= 10.).count();
                let avg =
                    ranked.iter().map(|r| n(r, "pos")).sum::<f64>() / (ranked.len().max(1) as f64);
                let clicks: Vec<f64> = d.clicks_weeks.iter().map(|w| num(w, "clicks")).collect();
                let k = clicks.len();
                let month: f64 = clicks[k.saturating_sub(4)..].iter().sum();
                let before: f64 = clicks[k.saturating_sub(8)..k.saturating_sub(4)]
                    .iter()
                    .sum();
                let up = rows.iter().filter(|r| n(r, "change") > 0.).count();
                let down = rows.iter().filter(|r| n(r, "change") < 0.).count();
                let avg_s = js::to_fixed(avg, 1);
                let avg_n: f64 = avg_s.parse().unwrap_or(0.);
                // No made-up history (a fresh company saw a sample curve): the small lines show only
                // what was measured, none before there's a ranked keyword.
                let spark: Vec<Value> = if ranked.is_empty() {
                    vec![]
                } else {
                    vec![js::jnum(-avg_n)]
                };
                let last_label = d
                    .clicks_weeks
                    .last()
                    .map_or_else(|| "—".to_owned(), |w| fs(w, "label"));
                self.p.page(
                    json!({
                        "table": tb.summary, "suggestions": self.suggestions(),
                        "clicksMonth": js::locale(month), "clicksChange": if before != 0. && !before.is_nan() { js::jnum(js::round((month - before) / before * 100.)) } else { json!(0) },
                        "clicksSpark": d.clicks_weeks.iter().map(|w| w["clicks"].clone()).collect::<Vec<_>>(),
                        "weeks": d.clicks_weeks.iter().map(|w| pick(w, &["label", "clicks"])).collect::<Vec<_>>(),
                        "lastWeekClicks": js::locale(clicks.last().copied().unwrap_or(0.)), "chartCaption": format!("Search Console · week of {last_label}"),
                        "onPageOne": format!("{top10} of {}", rows.len()), "onPageOneSpark": if rows.is_empty() { json!([]) } else { json!([top10]) },
                        "connected": !d.clicks_weeks.is_empty(), "tracked": rows.len(),
                        "avgPosition": avg_s, "avgSpark": spark, "ranking": ranked.len(),
                        "moved": format!("{up} up · {down} down"),
                    }),
                    rows,
                    None,
                )
            }
            "search.rankingsDetail" => {
                let with_d = |x: &Value| {
                    let mut o = obj_of(x);
                    set(&mut o, "d", signed(x.get("d").cloned()));
                    o
                };
                let queries = part(
                    "Queries",
                    ["query", "queries"],
                    vec![
                        t("q", "Query", "text", 260, false, json!({ "frozen": true })),
                        tt("clicks", "Clicks", "number", 90, true),
                        tt("imp", "Impressions", "number", 110, true),
                        tt("ctr", "CTR", "text", 70, true),
                        tt("pos", "Position", "number", 90, true),
                        tt("d", "Change", "number", 90, true),
                    ],
                    rows_of(d.queries.iter().map(with_d).collect()),
                    None,
                );
                let pages = part(
                    "Pages",
                    ["page", "pages"],
                    vec![
                        t("url", "Page", "url", 300, false, json!({ "frozen": true })),
                        tt("clicks", "Clicks", "number", 90, true),
                        tt("imp", "Impressions", "number", 110, true),
                        tt("pos", "Position", "number", 90, true),
                        tt("d", "Change", "number", 90, true),
                    ],
                    rows_of(d.rank_pages.iter().map(with_d).collect()),
                    None,
                );
                let bands = part(
                    "Keyword bands",
                    ["band", "bands"],
                    vec![
                        tt("band", "Position", "text", 140, false),
                        tt("n", "Keywords", "number", 110, true),
                        tt("d", "Change (week)", "number", 130, true),
                    ],
                    rows_of(
                        d.bands
                            .iter()
                            .map(|b| {
                                let at = |i: usize| b.get(i).cloned();
                                vec![
                                    ("band".into(), at(0)),
                                    ("n".into(), at(1)),
                                    ("d".into(), signed(at(2))),
                                ]
                            })
                            .collect(),
                    ),
                    None,
                );
                self.p.page(
                    json!({ "queries": queries.value(), "pages": pages.value(), "bands": bands.value(), "goal": d.goal, "bing": d.bing }),
                    vec![],
                    None,
                )
            }
            "search.ai" => {
                let tb = self.prompts_table();
                let rows = tb.rows;
                let named = |k: &str| {
                    rows.iter()
                        .filter(|r| !cell(r, k).contains("Not named"))
                        .count()
                };
                let zero = json!({ "label": "", "chatgpt": 0, "gemini": 0, "overview": 0 });
                let now = d.named_weeks.last().unwrap_or(&zero);
                let prev = if d.named_weeks.len() >= 2 {
                    &d.named_weeks[d.named_weeks.len() - 2]
                } else {
                    now
                };
                let total = |w: &Value| num(w, "chatgpt") + num(w, "gemini") + num(w, "overview");
                let engines = [
                    ("chatgpt", "ChatGPT"),
                    ("gemini", "Gemini"),
                    ("overview", "AI Overview"),
                ];
                let mut summary = tb.summary;
                summary["topics"] = json!(self.topics());
                self.p.page(
                    json!({
                        "table": summary, "suggestions": d.prompt_suggestions,
                        "named": format!("{} of {}", engines.iter().map(|(k, _)| named(k)).sum::<usize>(), rows.len() * 3),
                        "namedChange": js::jnum(total(now) - total(prev)),
                        "namedSpark": d.named_weeks.iter().map(|w| js::jnum(total(w))).collect::<Vec<_>>(),
                        "engines": engines.iter().map(|(k, label)| json!({
                            "key": k, "label": label, "value": format!("{} of {}", named(k), rows.len()),
                            "change": js::jnum(num(now, k) - num(prev, k)), "spark": d.named_weeks.iter().map(|w| w[*k].clone()).collect::<Vec<_>>(),
                        })).collect::<Vec<_>>(),
                        "weeks": d.named_weeks.iter().map(|w| pick(w, &["label", "chatgpt", "gemini", "overview"])).collect::<Vec<_>>(),
                        "nowTotal": js::num_str(total(now)),
                        "chartCaption": format!("{} questions × 3 engines · checked Mondays", d.prompts.len()),
                    }),
                    rows,
                    None,
                )
            }
            "search.pages" => {
                let tb = self.audit_table();
                let rows = tb.rows;
                let total = js::to_number(&tb.summary["total"]);
                let to_opt = rows
                    .iter()
                    // The pages that need work (the screen says "N to optimize"; the app compared with
                    // "Optimize", a word no cell has, so it always said 0).
                    .filter(|r| cell(r, "group") == "Needs work")
                    .count();
                let avg = js::round(
                    rows.iter().map(|r| n(r, "score")).sum::<f64>() / (rows.len().max(1) as f64),
                );
                self.p.page(
                    json!({ "table": tb.summary, "pages": plural(total, "page"), "toOptimize": to_opt, "avgScore": js::jnum(avg) }),
                    rows,
                    None,
                )
            }
            "search.plan" => {
                let tb = self.plan_table();
                let rows = tb.rows;
                let count = |st: &str| rows.iter().filter(|r| cell(r, "stage") == st).count();
                // What is due next is still to be written or approved: not a page that's out already.
                let next = rows
                    .iter()
                    .filter(|r| !["Approved", "Published"].contains(&cell(r, "stage").as_str()))
                    .map(|r| cell(r, "due"))
                    .filter(|d| !d.is_empty())
                    .min()
                    .or_else(|| rows.first().map(|r| cell(r, "due")))
                    .map_or(Value::Null, |d| json!(d));
                self.p.page(
                    json!({ "table": tb.summary, "planned": format!("{} planned", plural(rows.len() as f64, "page")), "writing": count("Writing"), "yours": count("Your turn"), "nextDue": next }),
                    rows,
                    None,
                )
            }
            _ => return None,
        })
    }

    /// One of Search's tables (`/api/l/<id>`).
    pub fn list(&self, id: &str, cursor: Option<&str>) -> Option<Value> {
        let merge = |s: Value, extra: Value| {
            let mut s = s;
            if let (Value::Object(m), Value::Object(x)) = (&mut s, extra) {
                for (k, v) in x {
                    m.insert(k, v);
                }
            }
            s
        };
        Some(match id {
            "search.tracked" => {
                let tb = self.tracked_table();
                let kws: Vec<String> = self
                    .d
                    .tracked
                    .iter()
                    .map(|x| fs(x, "kw").to_lowercase())
                    .collect();
                self.p.page_of(
                    merge(
                        tb.summary,
                        json!({ "suggestions": self.suggestions(), "keywords": kws }),
                    ),
                    tb.rows,
                    cursor,
                )
            }
            "search.prompts" => {
                let tb = self.prompts_table();
                self.p.page_of(merge(tb.summary, json!({ "topics": self.topics(), "suggestions": self.d.prompt_suggestions })), tb.rows, cursor)
            }
            "search.compRankings" => {
                let tb = self.comp_rankings_table();
                self.p.page_of(tb.summary, tb.rows, cursor)
            }
            "search.audit" => {
                let tb = self.audit_table();
                self.p.page_of(tb.summary, tb.rows, cursor)
            }
            _ => return None,
        })
    }

    /// Keyword ideas for a seed (Flows › Tools): the ideas the data adapter gave, as a table.
    pub fn tool_keywords(&self, seed: &str, ideas: &[Value]) -> Value {
        let rows = ideas.iter().enumerate().map(|(i, x)| {
            vec![
                ("id".into(), Some(json!(format!("k{}", i + 1)))),
                ("kw".into(), f(x, "keyword")),
                ("sv".into(), f(x, "sv")),
                ("kd".into(), f(x, "kd")),
                ("cpc".into(), f(x, "cpc")),
                ("intent".into(), f(x, "intent")),
            ]
        });
        self.table_page(part(
            &format!("Ideas for “{seed}”"),
            ["keyword", "keywords"],
            vec![
                tt("kw", "Keyword", "text", 280, false),
                tt("sv", "SV", "number", 90, true),
                tt("kd", "KD", "number", 70, true),
                tt("cpc", "CPC", "text", 80, false),
                tt("intent", "Buying stage", "pick", 140, false),
            ],
            rows_of(rows.collect()),
            None,
        ))
    }
    /// A keyword's top 10 (Flows › Tools): `serp` is the results with our last read of each site.
    pub fn tool_serp(&self, kw: &str, serp: &[Value]) -> Value {
        self.table_page(part(
            &format!("Top 10 · {kw}"),
            ["result", "results"],
            vec![
                tt("pos", "#", "number", 50, true),
                tt("domain", "Site", "text", 170, false),
                tt("title", "Title", "text", 320, false),
                tt("words", "Words", "number", 80, true),
                tt("dr", "DR", "number", 60, true),
                tt("type", "Type", "pick", 100, false),
            ],
            rows_of(serp.iter().map(obj_of).collect()),
            None,
        ))
    }
    pub fn tool_topical_map(&self) -> Value {
        let d = self.d;
        let first = d.competitors.first().map(|c| c["domain"].clone());
        let mut ks: Vec<Value> = d
            .comp_keywords
            .iter()
            .filter(|k| {
                !js::truthy(&k["domain"])
                    || first
                        .as_ref()
                        .is_some_and(|f| js::strict_eq(&k["domain"], f))
            })
            .cloned()
            .collect();
        ks.extend(
            d.kw_research
                .iter()
                .map(|r| json!({ "id": r["id"], "keyword": r["keyword"], "sv": r["sv"] })),
        );
        static RENEW: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new("renew|evergreen|notice").expect("re"));
        static CLAUSE: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new("clause").expect("re"));
        static APPROVE: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new("approv|workflow|redlin").expect("re"));
        static WS: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r"\s+").expect("re"));
        let rows = ks
            .iter()
            .map(|k| {
                let kw = fs(k, "keyword");
                let topic = if RENEW.is_match(&kw) {
                    "Renewals"
                } else if CLAUSE.is_match(&kw) {
                    "Clauses"
                } else if APPROVE.is_match(&kw) {
                    "Approvals"
                } else {
                    "Choosing a tool"
                };
                let covered = if js::truthy(&k["you"]) {
                    format!("/guides/{}", WS.replace_all(&kw, "-"))
                } else {
                    "Not covered".into()
                };
                vec![
                    ("id".into(), f(k, "id")),
                    ("topic".into(), Some(json!(topic))),
                    ("kw".into(), f(k, "keyword")),
                    ("sv".into(), f(k, "sv")),
                    ("covered".into(), Some(json!(covered))),
                ]
            })
            .collect();
        self.table_page(part(
            "Topical map",
            ["keyword", "keywords"],
            vec![
                tt("topic", "Topic", "pick", 160, false),
                tt("kw", "Keyword", "text", 260, false),
                tt("sv", "SV", "number", 80, true),
                tt("covered", "Your page", "url", 240, false),
            ],
            rows_of(rows),
            None,
        ))
    }
    pub fn tool_cannibalisation(&self) -> Value {
        self.table_page(part(
            "Cannibalisation",
            ["keyword", "keywords"],
            vec![
                tt("kw", "Keyword", "text", 240, false),
                tt("a", "Page A", "url", 240, false),
                tt("b", "Page B", "url", 240, false),
                tt("pos", "Positions", "text", 100, false),
            ],
            rows_of(self.d.cannibal.iter().map(obj_of).collect()),
            None,
        ))
    }
}

/// `{ k: x.k, … }` for the keys `x` has (a missing one is left out, as JSON drops undefined).
fn pick(x: &Value, keys: &[&str]) -> Value {
    let mut m = Map::new();
    for k in keys {
        if let Some(v) = x.get(*k) {
            m.insert((*k).into(), v.clone());
        }
    }
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_follow_the_cursor_like_the_app() {
        let p = Pager {
            version: 3,
            updated_at: "x".into(),
        };
        let all: Vec<Value> = (0..60).map(|i| json!(i)).collect();
        let a = p.page_of(json!({}), all.clone(), None);
        assert_eq!(a["rows"].as_array().map(Vec::len), Some(50));
        assert_eq!(a["nextCursor"], "50");
        let b = p.page_of(json!({}), all, Some("50"));
        assert_eq!(b["rows"].as_array().map(Vec::len), Some(10));
        assert!(b["nextCursor"].is_null());
    }
    #[test]
    fn rows_say_dash_for_undefined() {
        let r = rows_of(vec![vec![
            ("a".into(), None),
            ("b".into(), Some(json!(2.5))),
        ]]);
        assert_eq!(
            r[0],
            json!({ "id": "r1", "cells": { "a": "—", "b": "2.5" } })
        );
    }
}
