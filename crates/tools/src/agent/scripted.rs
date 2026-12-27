//! Scripted stand-in for the AI (WRITER=mock; Node `agent/scripted.ts`). Same tools, same message shapes,
//! deterministic: interviews for the ICP, pushes back on vague answers, proposes the standard plan, then builds it.

use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

pub fn new_id(prefix: &str) -> String {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).expect("the system random number source failed");
    format!(
        "{prefix}{}",
        b.iter().map(|x| format!("{x:02x}")).collect::<String>()
    )
}
fn text(t: &str) -> Value {
    json!({ "type": "text", "text": t })
}
fn tool(name: &str, input: Value) -> Value {
    json!({ "type": "tool_use", "id": new_id("toolu_mock_"), "name": name, "input": input })
}
fn re(p: &str) -> Regex {
    Regex::new(p).expect("re")
}

pub enum Employees {
    Range(i64, i64),
    Suggest,
}

static SUGGEST: LazyLock<Regex> = LazyLock::new(|| re("suggest|not sure|no idea|you pick"));
static NUM: LazyLock<Regex> = LazyLock::new(|| re(r"\d+"));
static UNDER: LazyLock<Regex> = LazyLock::new(|| re("under|below|less|up to|<|max"));
static OVER: LazyLock<Regex> = LazyLock::new(|| re(r"over|above|more|\+|plus|min"));

pub fn parse_employees(s: &str) -> Option<Employees> {
    let t = s.to_lowercase().replace(',', "");
    if SUGGEST.is_match(&t) {
        return Some(Employees::Suggest);
    }
    let nums: Vec<i64> = NUM
        .find_iter(&t)
        .filter_map(|m| m.as_str().parse().ok())
        .collect();
    match nums.as_slice() {
        [a, b, ..] => Some(Employees::Range(*a.min(b), *a.max(b))),
        [n] if UNDER.is_match(&t) => Some(Employees::Range(1, *n)),
        [n] if OVER.is_match(&t) => Some(Employees::Range(*n, 100_000)),
        _ => None,
    }
}

static SPLIT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i),| and |/"));
fn list(s: &str) -> Vec<String> {
    SPLIT
        .split(s)
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(str::to_owned)
        .collect()
}

fn guess_industry(s: &str) -> String {
    let t = s.to_lowercase();
    let known = [
        "skincare",
        "beauty",
        "apparel",
        "fintech",
        "saas",
        "software",
        "professional services",
        "legal",
        "ecommerce",
        "e-commerce",
        "healthcare",
        "logistics",
        "real estate",
        "food",
        "fitness",
    ];
    let hit: Vec<&str> = known.into_iter().filter(|k| t.contains(k)).collect();
    if !hit.is_empty() {
        let dtc = if t.contains("dtc") || t.contains("direct") {
            "DTC "
        } else {
            ""
        };
        return format!("{dtc}{}", hit.join(" "));
    }
    // A short name that ends on a whole word, never cut mid-word.
    let first = s.split(['.', ',']).next().unwrap_or("").trim();
    let words: Vec<&str> = first.split_whitespace().collect();
    let mut out = String::new();
    for w in &words {
        let next = format!("{out} {w}").trim().to_owned();
        if next.encode_utf16().count() > 40 {
            break;
        }
        out = next;
    }
    if !out.is_empty() {
        out
    } else if let Some(w) = words.first().filter(|w| !w.is_empty()) {
        (*w).to_owned()
    } else {
        s.to_owned()
    }
}

fn has_list(v: &Value) -> bool {
    match v {
        Value::Array(a) => !a.is_empty(),
        Value::String(s) => !s.is_empty(),
        Value::Null => false,
        _ => true,
    }
}

fn next_ask(brief: &Value) -> Option<Vec<Value>> {
    if brief.get("employees_min").is_none() {
        return Some(vec![tool(
            "ask_user",
            json!({ "field": "employees", "question": "What size companies should I look for?", "options": ["11 to 50", "51 to 200", "11 to 200", "201 to 1,000", "Not sure, suggest one"], "multi": false, "why": "Keeps the list to companies the right size for you." }),
        )]);
    }
    if !has_list(&brief["countries"]) {
        return Some(vec![tool(
            "ask_user",
            json!({ "field": "countries", "question": "Which countries should I search?", "options": ["United States", "US and Canada", "UK and EU", "India", "Anywhere"], "multi": false, "why": "Data coverage and good send times differ a lot by region." }),
        )]);
    }
    if !has_list(&brief["personas"]) {
        return Some(vec![tool(
            "ask_user",
            json!({ "field": "personas", "question": "Who should I find at each company? Pick all that apply.", "options": ["Founder or CEO", "Head of Growth", "Performance Marketing Manager", "CMO"], "multi": true, "why": "I only look up these roles at each company." }),
        )]);
    }
    if brief.get("exclusions").is_none() {
        return Some(vec![tool(
            "ask_user",
            json!({ "field": "exclusions", "question": "Anyone I should never include?", "options": ["Agencies", "Existing customers", "Competitors", "No exclusions"], "multi": true, "why": "They are dropped before anything else runs." }),
        )]);
    }
    None
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_owned))
        .collect()
}

fn num(v: &Value) -> String {
    match v {
        Value::Number(n) => n.as_f64().map_or_else(
            || n.to_string(),
            |f| {
                if f.fract() == 0. {
                    format!("{f:.0}")
                } else {
                    f.to_string()
                }
            },
        ),
        Value::String(s) => s.clone(),
        Value::Null => "undefined".into(),
        other => other.to_string(),
    }
}

pub fn standard_plan(brief: &Value) -> Value {
    let industry = brief["industry"]
        .as_str()
        .unwrap_or("the target category")
        .to_owned();
    let max = brief["employees_max"].as_f64().unwrap_or(f64::NAN);
    let range = format!(
        "{} to {}",
        num(&brief["employees_min"]),
        if max >= 100_000. {
            "any size".to_owned()
        } else {
            num(&brief["employees_max"])
        }
    );
    let no = re("(?i)^no ");
    let exclude: Vec<String> = strs(&brief["exclusions"])
        .into_iter()
        .filter(|x| !no.is_match(x))
        .collect();
    let signals = strs(&brief["signals"]);
    let roles = if signals.is_empty() {
        json!(["growth", "performance marketing", "paid social"])
    } else {
        json!(signals)
    };
    let not_one = if exclude.is_empty() {
        String::new()
    } else {
        format!(", and not one of: {}", exclude.join(", "))
    };
    json!({
        "summary": format!("Find {industry} companies with {range} employees in {}, score fit, find {}, verify emails and write a first line.", strs(&brief["countries"]).join(", "), strs(&brief["personas"]).join(" or ")),
        "search": { "keywords": [industry], "countries": brief["countries"], "employees_min": brief["employees_min"], "employees_max": if max.is_nan() { Value::Null } else { json!(max.min(100_000.)) }, "limit": 25 },
        "columns": [
            { "key": "fit", "name": "ICP fit", "kind": "judge", "config": { "question": format!("Is {{{{company}}}} a {industry} company with {range} employees{not_one}?"), "context": { "company": "{{company}}", "domain": "{{domain}}", "employees": "{{employees}}", "is_agency": "{{_source.is_agency}}" }, "accept_above": 0.6, "reject_below": 0.3 } },
            { "key": "hiring", "name": "Hiring signal", "kind": "enrichment", "config": { "op": "hiring.signals", "input": { "domain": "{{domain}}", "roles": roles } }, "run_condition": "{{fit.verdict}} !== 'drop'" },
            { "key": "contact", "name": "Decision maker", "kind": "enrichment", "config": { "op": "decision_maker", "input": { "domain": "{{domain}}", "titles": brief["personas"] } }, "run_condition": "{{fit.verdict}} === 'keep'" },
            { "key": "email", "name": "Work email", "kind": "waterfall", "config": { "steps": [{ "op": "email.find", "input": { "full_name": "{{contact.name}}", "domain": "{{domain}}" } }], "verify": { "op": "email.verify", "input": { "email": "{{__value.email}}" }, "accept": ["valid"] }, "max_cost_usd": 0.05 }, "run_condition": "!!{{contact.name}}" },
            { "key": "first_line", "name": "First line", "kind": "ai", "config": { "prompt": "Write a first line for {{contact.first_name}} at {{company}} based on their hiring signal.", "context": { "first_name": "{{contact.first_name}}", "company": "{{company}}", "hiring": "{{hiring}}" }, "copy_check": true }, "run_condition": "!!{{email.email}}" }
        ],
        "estimate_note": "About 25 companies. Contacts, emails and first lines only run on companies that pass the fit check."
    })
}

fn find_use(history: &[(String, Value)], pred: impl Fn(&Value) -> bool) -> Option<&Value> {
    history
        .iter()
        .rev()
        .flat_map(|(_, c)| c.as_array().into_iter().flatten())
        .find(|b| b["type"] == "tool_use" && pred(b))
}

fn merge(table: &str, brief: Value) -> Value {
    json!({ "table_id": table, "brief": brief })
}

static ANYWHERE: LazyLock<Regex> = LazyLock::new(|| re("(?i)anywhere|global|worldwide|everywhere"));
static VAGUE_WHO: LazyLock<Regex> = LazyLock::new(|| re("(?i)decision makers?|anyone|whoever"));
static NONE: LazyLock<Regex> = LazyLock::new(|| re("(?i)no exclusions|none"));

pub fn turn(history: &[(String, Value)], brief: &Value, table: &str) -> Vec<Value> {
    let Some((_, last)) = history.last().filter(|(r, _)| r == "user") else {
        return vec![text("Tell me who you want to reach.")];
    };
    let blocks = last.as_array().cloned().unwrap_or_default();
    let results: Vec<&Value> = blocks
        .iter()
        .filter(|b| b["type"] == "tool_result")
        .collect();
    if results.is_empty() {
        let said = blocks
            .iter()
            .find(|b| b["type"] == "text")
            .and_then(|b| b["text"].as_str())
            .unwrap_or("");
        if !has_list(&brief["offer"]) {
            return vec![
                text("Got it. I saved what you described and will ask about the gaps."),
                tool(
                    "set_brief",
                    merge(
                        table,
                        json!({ "offer": said, "industry": guess_industry(said) }),
                    ),
                ),
            ];
        }
        return next_ask(brief).unwrap_or_else(|| {
            vec![text(
                "Noted. Tell me which column to change, or ask me to rerun the table.",
            )]
        });
    }
    let r = results[0];
    let tu = find_use(history, |b| b["id"] == r["tool_use_id"]);
    let out: Value = r["content"]
        .as_str()
        .and_then(|c| serde_json::from_str(c).ok())
        .unwrap_or(Value::Null);
    if let Some(failed) = results.iter().find(|b| b["is_error"] == true) {
        let e: Value = failed["content"]
            .as_str()
            .and_then(|c| serde_json::from_str(c).ok())
            .unwrap_or(Value::Null);
        return vec![text(&format!(
            "That failed: {}. I stopped so nothing else runs.",
            e["error"].as_str().unwrap_or("unknown error")
        ))];
    }
    match tu.and_then(|t| t["name"].as_str()) {
        Some("set_brief") => {
            let b = if out["brief"].is_object() {
                &out["brief"]
            } else {
                brief
            };
            next_ask(b).unwrap_or_else(|| {
                vec![
                    text("That is enough to build on. Here is the plan."),
                    tool("propose_plan", standard_plan(b)),
                ]
            })
        }
        Some("ask_user") => {
            let answer = match &out["answer"] {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            let field = tu.map_or("", |t| t["input"]["field"].as_str().unwrap_or(""));
            match field {
                "employees" => match parse_employees(&answer) {
                    Some(Employees::Suggest) => vec![
                        text(
                            "I will use 11 to 200. Companies that size usually spend real money on ads but rarely have a full in-house team.",
                        ),
                        tool(
                            "set_brief",
                            merge(table, json!({ "employees_min": 11, "employees_max": 200 })),
                        ),
                    ],
                    None => vec![tool(
                        "ask_user",
                        json!({ "field": "employees", "question": format!("\"{answer}\" is hard to search on. Roughly how many employees?"), "options": ["11 to 50", "51 to 200", "201 to 1,000", "Not sure, suggest one"], "multi": false, "why": "I need numbers to filter on." }),
                    )],
                    Some(Employees::Range(a, b)) => vec![tool(
                        "set_brief",
                        merge(table, json!({ "employees_min": a, "employees_max": b })),
                    )],
                },
                "countries" => {
                    if ANYWHERE.is_match(&answer) {
                        return vec![tool(
                            "ask_user",
                            json!({ "field": "countries", "question": "Anywhere works, but contact data and send times vary a lot by region. Start with one region?", "options": ["United States", "UK and EU", "India", "Keep it global"], "multi": false, "why": "Starting narrow makes the first results more accurate." }),
                        )];
                    }
                    let l = answer.to_lowercase();
                    let countries: Vec<String> = if l.contains("keep it global") {
                        vec!["Global".into()]
                    } else if l.contains("us and canada") {
                        vec!["United States".into(), "Canada".into()]
                    } else if l.contains("uk and eu") {
                        vec!["United Kingdom".into(), "European Union".into()]
                    } else {
                        list(&answer)
                    };
                    vec![tool(
                        "set_brief",
                        merge(table, json!({ "countries": countries })),
                    )]
                }
                "personas" => {
                    let personas = list(&answer);
                    if personas.is_empty() || VAGUE_WHO.is_match(&answer) {
                        return vec![tool(
                            "ask_user",
                            json!({ "field": "personas", "question": "Which titles count as the decision maker?", "options": ["Founder or CEO", "Head of Growth", "CMO", "VP Marketing"], "multi": true, "why": "Specific titles find the right person instead of a random manager." }),
                        )];
                    }
                    vec![tool(
                        "set_brief",
                        merge(table, json!({ "personas": personas })),
                    )]
                }
                "exclusions" => {
                    let ex = if NONE.is_match(&answer) {
                        vec![]
                    } else {
                        list(&answer)
                    };
                    vec![tool("set_brief", merge(table, json!({ "exclusions": ex })))]
                }
                _ => vec![tool("set_brief", merge(table, json!({ "notes": answer })))],
            }
        }
        Some("propose_plan") => {
            if out["approved"] != true {
                return vec![text("Tell me what to change and I will update the plan.")];
            }
            let mut input = json!({ "table_id": table });
            if let (Some(o), Some(s)) = (
                input.as_object_mut(),
                tu.and_then(|t| t["input"]["search"].as_object()),
            ) {
                o.extend(s.clone());
            }
            vec![
                text("Building the table. Searching first."),
                tool("search_companies", input),
            ]
        }
        Some("search_companies") => {
            let plan = find_use(history, |b| b["name"] == "propose_plan")
                .map(|b| b["input"].clone())
                .unwrap_or(Value::Null);
            let added = &out["added"];
            if added.is_null() || added == 0 || added == false {
                return vec![text(
                    "The search found no new companies. Try widening the employee range or countries.",
                )];
            }
            plan["columns"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| tool("add_column", json!({ "table_id": table, "column": c })))
                .collect()
        }
        Some("add_column") => {
            let plan = find_use(history, |b| b["name"] == "propose_plan")
                .map(|b| b["input"].clone())
                .unwrap_or(Value::Null);
            let keys: Vec<Value> = plan["columns"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| c["key"].clone())
                .collect();
            vec![tool(
                "run_columns",
                json!({ "table_id": table, "column_keys": keys }),
            )]
        }
        Some("run_columns") => vec![text(
            "Running now. Every company goes through the fit check first; the rest only runs on the ones that pass. Watch the table fill in.",
        )],
        _ => vec![text("Done.")],
    }
}
