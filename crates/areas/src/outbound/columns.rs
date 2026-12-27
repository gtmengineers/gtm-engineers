//! "+ Add column" (Node `pipeline/outbound/columns.ts`): the catalog, the best column for each input, the column built
//! from the panel's choices, its price, which rows a run takes, coverage, columns filled by hand, edit/duplicate/test,
//! formula from words and the formula preview.

use super::tbl::{cfu, cols, credit_usd, cut, is_key, jnum, js_string, num, s, snake, truthy};
use super::wf;
use super::{Error, Result, say};
use gtm_engine::ColumnRecord;
use regex::Regex;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::sync::LazyLock;

/// The catalog, as Node has it (`vectors/gen-obtables.mts` writes it; regexes as their sources).
pub static CATALOG: LazyLock<Vec<Value>> =
    LazyLock::new(|| serde_json::from_str(include_str!("catalog.json")).expect("catalog"));
pub fn item(id: &str) -> Option<&'static Value> {
    CATALOG.iter().find(|i| i["id"] == id)
}

fn numd(v: &Value, d: f64) -> f64 {
    if v.is_null() { d } else { num(v) }
}
fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}
fn re(src: &str) -> Regex {
    Regex::new(src).unwrap_or_else(|_| Regex::new("$^").expect("never"))
}
fn put(o: &mut Value, k: &str, v: Option<Value>) {
    if let Some(v) = v {
        o[k] = v;
    }
}

// ---- What the inputs can map to ---------------------------------------------------------------------------------------
const KNOWN: &[(&str, &[&str])] = &[
    ("phone", &["phone", "line_type"]),
    ("personal_email", &["email"]),
    ("linkedin", &["linkedin_url"]),
    ("domain", &["domain"]),
    (
        "company",
        &[
            "name",
            "domain",
            "industry",
            "employees",
            "founded",
            "location",
            "linkedin_url",
        ],
    ),
];

/// Every column, plus the named parts of columns that hold a record (a decision maker's name, a found email…).
pub async fn map_options(db: &PgPool, table: &str) -> Result<Vec<Value>> {
    let mut out = vec![];
    for c in cols(db, table).await? {
        out.push(json!({ "value": c.key, "label": c.name }));
        if c.kind == "input" {
            continue;
        }
        let sample: Vec<Value> = sqlx::query_scalar("select value->'data' from cells where column_id = $1 and status = 'done' and jsonb_typeof(value->'data') = 'object' limit 5")
            .bind(c.id).fetch_all(db).await?;
        let mut fields: Vec<String> = vec![];
        let mut add = |f: &str| {
            if !fields.iter().any(|x| x == f) {
                fields.push(f.into())
            }
        };
        for d in &sample {
            for (k, v) in d.as_object().into_iter().flatten() {
                if (v.is_string() || v.is_number())
                    && !["tried", "chain", "provider"].contains(&k.as_str())
                    && !k.starts_with('_')
                {
                    add(k);
                }
            }
        }
        if c.kind == "enrichment" && c.config["op"] == "decision_maker" {
            for f in ["name", "title", "linkedin_url"] {
                add(f);
            }
        }
        if c.kind == "waterfall" {
            let known: &[&str] = match c.config["wtype"].as_str() {
                Some(t) => KNOWN.iter().find(|k| k.0 == t).map(|k| k.1).unwrap_or(&[]),
                None => &["email"],
            };
            for f in known {
                add(f);
            }
        }
        for f in fields {
            out.push(json!({ "value": format!("{}.{f}", c.key), "label": format!("{} › {}", c.name, f.replace('_', " ")) }));
        }
    }
    Ok(out)
}

/// The best column for each input, from names: "domain" ← Domain, "full_name" ← Decision maker › name.
pub fn guess_mapping(item: &Value, options: &[Value]) -> Value {
    let mut m = Map::new();
    let li = re("linkedin");
    for inp in item["inputs"].as_array().into_iter().flatten() {
        let key = s(&inp["key"]);
        let fields: Option<Vec<String>> =
            inp["fields"].as_array().map(|a| a.iter().map(s).collect());
        for g in inp["guess"].as_array().into_iter().flatten() {
            let r = re(&s(g));
            let val = |o: &Value| s(&o["value"]);
            let plain = options.iter().find(|o| {
                let v = val(o);
                !v.contains('.') && r.is_match(&v) && !(key != "linkedin_url" && li.is_match(&v))
            });
            let field = fields.as_ref().and_then(|fs| {
                options.iter().find(|o| {
                    let v = val(o);
                    let mut p = v.splitn(2, '.');
                    let (a, b) = (p.next().unwrap_or(""), p.next());
                    v.contains('.')
                        && r.is_match(a)
                        && b.is_some_and(|b| {
                            fs.iter().any(|f| f == b.split('.').next().unwrap_or(""))
                        })
                })
            });
            let hit = field.or_else(|| {
                plain.filter(|p| {
                    fields.is_none()
                        || !options
                            .iter()
                            .any(|o| val(o).starts_with(&format!("{}.", val(p))))
                })
            });
            if let Some(h) = hit {
                m.insert(key.clone(), h["value"].clone());
                break;
            }
        }
    }
    Value::Object(m)
}

// ---- Building the column -----------------------------------------------------------------------------------------------
/// A typed value instead of a column comes as "=text".
fn r(m: &Value, k: &str) -> Option<String> {
    let v = &m[k];
    if !truthy(v) {
        return None;
    }
    let v = js_string(v);
    Some(match v.strip_prefix('=') {
        Some(x) => x.into(),
        None => format!("{{{{{v}}}}}"),
    })
}
fn rv(m: &Value, k: &str) -> Option<Value> {
    r(m, k).map(Value::from)
}
/// `${ref(m.k)}` in a template string ("undefined" when unmapped).
fn ru(m: &Value, k: &str) -> String {
    r(m, k).unwrap_or_else(|| "undefined".into())
}
fn fields_of(m: &Value, keys: &[&str]) -> Value {
    let mut o = json!({});
    for k in keys {
        put(&mut o, k, rv(m, k));
    }
    o
}
/// A schedule's hour, time zone and row choice, checked.
fn at_of(a: &Value) -> Value {
    let mut x = json!({ "days": 1 });
    for (k, v) in a.as_object().into_iter().flatten() {
        x[k] = v.clone();
    }
    let s = super::tsched::clean(&x, &Value::Null);
    json!({ "hour": s["hour"], "tz": s["tz"], "which": s["which"] })
}
fn slug(x: &str) -> String {
    let s = cut(&snake(x), 30);
    if s.is_empty() { "column".into() } else { s }
}
/// "name: value" lines → an object.
pub fn lines(t: &Value) -> Value {
    let mut o = Map::new();
    for l in s(t).split('\n') {
        if let Some(i) = l.find(':').filter(|i| *i > 0) {
            let k = super::super::toolkit::js::trim(&l[..i]).to_string();
            if !k.is_empty() {
                o.insert(k, json!(super::super::toolkit::js::trim(&l[i + 1..])));
            }
        }
    }
    Value::Object(o)
}
fn split_words(t: &Value, by: &[char]) -> Vec<String> {
    s(t).split(|c| by.contains(&c))
        .map(|x| super::super::toolkit::js::trim(x).to_string())
        .filter(|x| !x.is_empty())
        .collect()
}
fn js_regex_ok(p: &str) -> bool {
    Regex::new(p).is_ok() || fancy_regex::Regex::new(p).is_ok()
}
/// `JSON.stringify`.
fn jstr<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

/// Node `buildSpec`: `{ key, name, kind, config, run_condition }`, or the words to show.
pub fn build_spec(
    b: &Value,
    existing: &[String],
    titles: &[String],
    agent: &str,
) -> std::result::Result<Value, String> {
    let item = item(&s(&b["item"])).ok_or("Pick something to add")?;
    let id = s(&item["id"]);
    let m = if b["mapping"].is_object() {
        b["mapping"].clone()
    } else {
        json!({})
    };
    for inp in item["inputs"].as_array().into_iter().flatten() {
        if inp["optional"] != true && !truthy(&m[s(&inp["key"])]) {
            return Err(format!("Map {} to a column", s(&inp["label"])));
        }
    }
    let typed = super::super::toolkit::js::trim(&s(&b["name"])).to_string();
    let name = if typed.is_empty() {
        s(&item["label"])
    } else {
        typed
    };
    let mut key = slug(&name);
    let mut i = 2;
    while existing.contains(&key) {
        key = format!("{}_{i}", slug(&name));
        i += 1;
    }
    let actions = item["group"] == "Actions";
    let mut extra = json!({});
    if item.get("waterfall").is_some()
        && ["auto", "na", "eu", "latam", "apac", "mea"].contains(&js_string(&b["region"]).as_str())
    {
        extra["region"] = b["region"].clone();
    }
    if truthy(&b["auto_run"]) {
        extra["auto_run"] = json!(true);
    }
    if agent == "abm" {
        extra["agent"] = json!(agent);
    }
    if num(&b["refresh_days"]) > 0. && !actions {
        extra["refresh_days"] = jnum(round(num(&b["refresh_days"])).min(365.));
        if truthy(&b["refresh_at"]) {
            extra["refresh_at"] = at_of(&b["refresh_at"]);
        }
    }
    if truthy(&b["rerun_on_change"]) && !actions {
        extra["rerun_on_change"] = json!(true);
    }
    let f = if b["fields"].is_null() {
        json!({})
    } else {
        b["fields"].clone()
    };
    let fs = |k: &str| s(&f[k]);
    let ft = |k: &str| super::super::toolkit::js::trim(&s(&f[k])).to_string();
    let text = super::super::toolkit::js::trim(&s(&b["text"])).to_string();
    let (kind, mut config): (&str, Value) = match id.as_str() {
        "work_email" => {
            let has_li = truthy(&m["linkedin_url"]);
            let has_name = truthy(&m["full_name"]) && truthy(&m["domain"]);
            if !has_li && !has_name {
                return Err(
                    "Work email needs a LinkedIn link, or a full name and company domain".into(),
                );
            }
            let mut input = json!({ "full_name": r(&m, "full_name").unwrap_or_default() });
            put(&mut input, "domain", rv(&m, "domain"));
            put(&mut input, "linkedin_url", rv(&m, "linkedin_url"));
            let mut c = work_email_config(input);
            if truthy(&b["prefs"]) {
                c["prefs"] = wf::explicit(&b["prefs"], None);
            }
            ("waterfall", c)
        }
        "phone" | "personal_email" | "linkedin" | "domain" | "company" => {
            let mut probe = json!({});
            for (k, v) in m.as_object().into_iter().flatten() {
                if truthy(v) {
                    probe[k] = json!(match k.as_str() {
                        "linkedin_url" => "https://www.linkedin.com/in/x",
                        "company_linkedin" => "https://www.linkedin.com/company/x",
                        "email" => "a@b.co",
                        "full_name" => "First Last",
                        _ => "acme",
                    });
                }
            }
            let ids = gtm_engine::waterfall::have(&probe);
            if !wf::providers(&id).iter().any(|p| {
                p["accepts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|a| ids.iter().any(|i| a == i))
            }) {
                let needs = match item["needs"].as_str() {
                    Some(n) => n.to_string(),
                    None => item["inputs"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|i| s(&i["label"]).to_lowercase())
                        .collect::<Vec<_>>()
                        .join(" or "),
                };
                return Err(format!("{} needs {needs}", s(&item["label"])));
            }
            let mut input = json!({});
            for (k, v) in m.as_object().into_iter().flatten() {
                if truthy(v) {
                    input[k] = json!(r(&m, k));
                }
            }
            let mut c = json!({ "wtype": id, "agent": agent, "input": input, "steps": [{ "op": "wf.find", "input": { "type": id, "provider": "auto" } }] });
            if truthy(&b["prefs"]) {
                c["prefs"] = wf::normalise_w(&id, &b["prefs"], true);
            }
            ("waterfall", c)
        }
        "find_people" => {
            let asked = split_words(&b["text"], &[',', '\n']);
            let list: Vec<String> = if asked.is_empty() {
                titles.to_vec()
            } else {
                asked
            };
            let l = round(numd(&b["limit"], 3.)).max(1.);
            // The people search's own limit: said, never cut to it.
            if let Some(most) = gtm_engine::registry::get_operation("people.at_company")
                .ok()
                .and_then(|o| o.most("limit"))
                .filter(|m| l > *m)
            {
                return Err(format!(
                    "The people search gives at most {most} people a company, so {} of the {l} you asked for would be left out. Choose {most} or fewer.",
                    l - most
                ));
            }
            let mut input = json!({});
            put(&mut input, "domain", rv(&m, "domain"));
            input["titles"] = json!(list);
            input["limit"] = if l.is_nan() { Value::Null } else { jnum(l) };
            (
                "enrichment",
                json!({ "op": "people.at_company", "input": input, "spawn": { "table_id": null } }),
            )
        }
        "link" => {
            if !truthy(&f["table_id"]) || f["table_id"] == "new" {
                return Err("Pick the table to look in".into());
            }
            if !truthy(&f["there"]) {
                return Err("Pick the column there that matches".into());
            }
            let mut c = json!({ "table_id": f["table_id"] });
            put(&mut c, "match", rv(&m, "match"));
            c["there"] = json!(js_string(&f["there"]));
            c["take"] = json!(if truthy(&f["take"]) {
                js_string(&f["take"])
            } else {
                "__count".into()
            });
            if f["how"] == "all" && truthy(&f["take"]) && f["take"] != "__count" {
                c["all"] = json!(true);
            }
            if f["op"] == "contains" {
                c["op"] = json!("contains");
            }
            ("link", c)
        }
        "instantly_lead" | "smartlead_lead" => {
            let app = if id.starts_with("instantly") {
                "instantly"
            } else {
                "smartlead"
            };
            let what = if ["find", "update", "remove"].iter().any(|w| f["what"] == *w) {
                f["what"].clone()
            } else {
                json!("find")
            };
            if what == "remove" && !truthy(&f["target"]) {
                return Err("Pick the campaign".into());
            }
            (
                "action",
                json!({ "action": "lead", "app": app, "what": what, "campaign": f["target"], "fields": fields_of(&m, &["email", "full_name", "company", "first_line"]) }),
            )
        }
        "hubspot_more" => {
            let what = if ["company", "deal", "list", "find"]
                .iter()
                .any(|w| f["what"] == *w)
            {
                f["what"].clone()
            } else {
                json!("company")
            };
            if what == "list" && !truthy(&f["list"]) {
                return Err("Pick the list".into());
            }
            let or_empty = |k: &str| {
                if f[k].is_null() {
                    json!("")
                } else {
                    f[k].clone()
                }
            };
            (
                "action",
                json!({ "action": "hubspot", "what": what, "list_id": f["list"], "deal_name": or_empty("deal_name"), "amount": or_empty("amount"), "fields": fields_of(&m, &["email", "full_name", "company", "domain", "title"]) }),
            )
        }
        "instantly_campaign" | "smartlead_campaign" => {
            if ft("target").is_empty() {
                return Err("Pick the campaign".into());
            }
            let app = if id.starts_with("instantly") {
                "instantly"
            } else {
                "smartlead"
            };
            (
                "action",
                json!({ "action": "sequencer", "app": app, "campaign": { "id": js_string(&f["target"]), "name": fs("target_name") }, "fields": fields_of(&m, &["email", "full_name", "company", "domain", "title", "first_line"]) }),
            )
        }
        "heyreach_campaign" | "heyreach_list" | "heyreach_stop" | "heyreach_remove"
        | "heyreach_tags" | "lemlist_campaign" | "attio_person" | "mixmax_sequence"
        | "luma_status" => {
            let (app, k, what) = match id.as_str() {
                "attio_person" => ("attio", "person", ""),
                "lemlist_campaign" => ("lemlist", "campaign", "campaign"),
                "heyreach_campaign" => ("heyreach", "campaign", "campaign"),
                "heyreach_list" => ("heyreach", "list", "list"),
                "heyreach_stop" => ("heyreach", "stop", "campaign"),
                "heyreach_remove" => ("heyreach", "remove", "list"),
                "heyreach_tags" => ("heyreach", "tags", ""),
                "mixmax_sequence" => ("mixmax", "sequence", "sequence"),
                _ => ("luma", "status", "event"),
            };
            if !what.is_empty() && ft("target").is_empty() {
                return Err(format!("Pick the {what}"));
            }
            if k == "tags" && ft("tags").is_empty() {
                return Err("Write the tags".into());
            }
            if app == "heyreach" && !truthy(&m["linkedin_url"]) {
                return Err("Map the LinkedIn link: HeyReach finds people by their profile".into());
            }
            if ["attio", "mixmax", "luma"].contains(&app) && !truthy(&m["email"]) {
                return Err("Map the email".into());
            }
            let mut target = json!({ "kind": k });
            let tid = fs("target");
            if !tid.is_empty() {
                target["id"] = json!(tid);
            }
            target["name"] = f["target_name"].clone();
            target["account"] = if truthy(&f["account"]) {
                f["account"].clone()
            } else {
                Value::Null
            };
            target["sender"] = if truthy(&f["sender"]) {
                f["sender"].clone()
            } else {
                Value::Null
            };
            if truthy(&f["tags"]) {
                target["tags"] = f["tags"].clone();
            }
            if truthy(&f["status"]) {
                target["status"] = f["status"].clone();
            }
            (
                "action",
                json!({ "action": "own", "app": app, "target": target, "fields": fields_of(&m, &["linkedin_url", "full_name", "email", "company", "title"]) }),
            )
        }
        "http" => {
            if !fs("url").starts_with("https://") {
                return Err("The URL must start with https://".into());
            }
            let mut c = json!({ "action": "http", "method": if f["method"] == "POST" { "POST" } else { "GET" }, "url": js_string(&f["url"]) });
            if !ft("fields").is_empty() {
                c["payload"] = lines(&f["fields"]);
            }
            if !ft("headers").is_empty() {
                c["headers"] = lines(&f["headers"]);
            }
            c["pick"] = json!(ft("pick"));
            ("action", c)
        }
        "crm_push" => {
            let sf = f["app"] == "salesforce";
            let mut c = json!({ "action": "crm", "app": if sf { "salesforce" } else { "hubspot" }, "mode": if f["mode"] == "create" { "create" } else { "update" } });
            if sf {
                c["object"] = json!(if f["object"] == "contact" {
                    "contact"
                } else {
                    "lead"
                });
            }
            c["fields"] = fields_of(&m, &["email", "full_name", "company", "title", "domain"]);
            ("action", c)
        }
        "slack" => {
            if ft("message").is_empty() {
                return Err("Write the message".into());
            }
            let ch = ft("channel");
            (
                "action",
                json!({ "action": "slack", "channel": if ch.is_empty() { "#general".into() } else { ch }, "message": js_string(&f["message"]), "unfurl_links": f["unfurl_links"] != "no", "unfurl_media": f["unfurl_media"] != "no" }),
            )
        }
        "write_table" => {
            let copy: Vec<String> = f["copy"]
                .as_array()
                .into_iter()
                .flatten()
                .map(js_string)
                .filter(|k| is_key(k.split('.').next().unwrap_or("")))
                .collect();
            if copy.is_empty() {
                return Err("Pick the columns to copy".into());
            }
            if !truthy(&f["table_id"]) {
                return Err("Pick the table to write to".into());
            }
            let names = lines(&f["rename"]);
            let there = |k: &str| {
                let v = if !names[k].is_null() {
                    s(&names[k])
                } else if !names[k.replace('.', "_")].is_null() {
                    s(&names[k.replace('.', "_")])
                } else {
                    k.replace('.', "_")
                };
                cut(super::super::toolkit::js::trim(&v), 60)
            };
            let each = f["each"].as_str().filter(|e| is_key(e)).map(str::to_owned);
            let upd = f["update_by"]
                .as_str()
                .filter(|u| copy.iter().any(|c| c == u))
                .map(there);
            let mut mapping = Map::new();
            for k in copy.iter().filter(|k| Some(*k) != each.as_ref()) {
                mapping.insert(there(k), json!(format!("{{{{{k}}}}}")));
            }
            for (k, v) in lines(&f["extra"]).as_object().into_iter().flatten() {
                let k = super::super::toolkit::js::trim(k);
                if !k.is_empty() {
                    mapping.insert(cut(k, 60), json!(s(v)));
                }
            }
            let mut c = json!({ "action": "write_table", "table_id": f["table_id"], "new_name": f["new_name"], "mapping": mapping });
            if let Some(e) = &each {
                c["each"] = json!(format!("{{{{{e}}}}}"));
                c["each_key"] = json!(e);
            }
            put(&mut c, "update_by", upd.map(Value::from));
            ("action", c)
        }
        "webhook" => {
            if !fs("url").starts_with("https://") {
                return Err("The URL must start with https://".into());
            }
            let mut c = json!({ "action": "webhook", "to": if f["to"].is_null() { json!("other") } else { f["to"].clone() }, "url": js_string(&f["url"]) });
            if !ft("fields").is_empty() {
                c["payload"] = lines(&f["fields"]);
            }
            if !ft("headers").is_empty() {
                c["headers"] = lines(&f["headers"]);
            }
            ("action", c)
        }
        "app" => {
            let raw = ft("args");
            let mut args = json!({});
            if raw.starts_with('{') {
                args = serde_json::from_str(&raw).map_err(|_| {
                    "Write one field per line, like name: {{full_name}}".to_string()
                })?;
            } else {
                for line in raw.split('\n') {
                    if let Some(i) = line.find(':').filter(|i| *i > 0) {
                        args[super::super::toolkit::js::trim(&line[..i])] =
                            json!(super::super::toolkit::js::trim(&line[i + 1..]));
                    }
                }
            }
            if ft("app").is_empty() || ft("tool").is_empty() {
                return Err("Name the app and the action".into());
            }
            (
                "action",
                json!({ "action": "app", "app": ft("app").to_lowercase(), "tool": ft("tool"), "args": args }),
            )
        }
        "audience" => {
            let p = if ["meta", "google", "linkedin"]
                .iter()
                .any(|x| f["platform"] == *x)
            {
                f["platform"].clone()
            } else {
                json!("meta")
            };
            let a = ft("audience");
            let mut c = json!({ "action": "audience", "platform": p, "audience": if a.is_empty() { "Audience".into() } else { a } });
            put(&mut c, "email", rv(&m, "email"));
            ("action", c)
        }
        "headcount" => (
            "enrichment",
            json!({ "op": "company.headcount", "input": fields_of(&m, &["domain"]) }),
        ),
        "web_traffic" => {
            let c = fs("country");
            let ok = c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase());
            let mut input = fields_of(&m, &["domain"]);
            input["country"] = if ok {
                f["country"].clone()
            } else {
                json!("US")
            };
            (
                "enrichment",
                json!({ "op": "domain.traffic", "input": input }),
            )
        }
        "open_roles" => {
            if !truthy(&m["domain"]) && !truthy(&m["company"]) {
                return Err("Open roles needs a domain or company name".into());
            }
            (
                "enrichment",
                json!({ "op": "company.jobs", "input": fields_of(&m, &["domain", "company"]) }),
            )
        }
        "domain_emails" => {
            let mut input = fields_of(&m, &["domain"]);
            let d = fs("department");
            if !d.is_empty() && d.bytes().all(|b| b.is_ascii_lowercase()) {
                input["department"] = f["department"].clone();
            }
            (
                "enrichment",
                json!({ "op": "domain.emails", "input": input }),
            )
        }
        "email_pattern" => (
            "enrichment",
            json!({ "op": "email.pattern", "input": fields_of(&m, &["full_name", "domain"]) }),
        ),
        "scrape_page" => (
            "enrichment",
            json!({ "op": "web.scrape", "input": fields_of(&m, &["url"]) }),
        ),
        "read_file" => {
            if text.is_empty() {
                return Err("Say what to pull out of the file".into());
            }
            (
                "research",
                json!({ "question": format!("Open the file at {{{{{}}}}} (a PDF or an image) and answer from what it says: {text}", js_string(&m["url"])) }),
            )
        }
        "tidy_domain" | "tidy_company" | "tidy_location" => {
            let fname = match id.as_str() {
                "tidy_domain" => "tidyDomain",
                "tidy_company" => "tidyCompany",
                _ => "tidyLocation",
            };
            (
                "formula",
                json!({ "expr": format!("{fname}({{{{{}}}}})", js_string(&m["value"])) }),
            )
        }
        "find_pattern" => {
            let p = match fs("what").as_str() {
                "own" => ft("pattern"),
                "email" => r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+".into(),
                "link" => r#"https?://[^\s"'<>]+"#.into(),
                "phone" => r"\+?\d[\d\s().-]{6,}\d".into(),
                "year" => r"\b(?:19|20)\d{2}\b".into(),
                _ => r"-?\d[\d,]*(?:\.\d+)?".into(),
            };
            if p.is_empty() {
                return Err("Write the pattern".into());
            }
            if !js_regex_ok(&p) {
                return Err("That pattern doesn't work".into());
            }
            (
                "formula",
                json!({ "expr": format!("regexFind({{{{{}}}}}, {})", js_string(&m["value"]), jstr(&p)) }),
            )
        }
        "spintax" => {
            let bare = re(r"\{\{[^}]*\}\}").replace_all(&text, "").to_string();
            if !re(r"\{[^{}]*\|[^{}]*\}").is_match(&bare) {
                return Err("Put the options in braces, split by |".into());
            }
            let sep = re(r"\{\{\s*[A-Za-z0-9_.]+\s*\}\}");
            let mut parts: Vec<String> = vec![];
            let mut last = 0;
            for mt in sep.find_iter(&text) {
                parts.push(text[last..mt.start()].to_string());
                parts.push(mt.as_str().to_string());
                last = mt.end();
            }
            parts.push(text[last..].to_string());
            let parts: Vec<String> = parts
                .into_iter()
                .filter(|x| !x.is_empty())
                .map(|x| {
                    if x.starts_with("{{") {
                        format!("String({x} == null ? \"\" : {x})")
                    } else {
                        jstr(&x)
                    }
                })
                .collect();
            let body = if parts.is_empty() {
                "\"\"".into()
            } else {
                parts.join(" + ")
            };
            ("formula", json!({ "expr": format!("spin({body})") }))
        }
        "round_robin" => {
            let owners = split_words(&f["owners"], &[',', '\n']);
            if owners.len() < 2 {
                return Err("List at least two owners".into());
            }
            (
                "formula",
                json!({ "expr": format!("roundRobin({}, {{{{{}}}}})", jstr(&owners), js_string(&m["key"])) }),
            )
        }
        "wait" => {
            let mins = numd(&f["minutes"], 60.);
            if mins.is_nan() || mins < 1. {
                return Err("Pick how long to wait".into());
            }
            let then: Vec<Value> = f["then"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|k| is_key(&js_string(k)))
                .cloned()
                .collect();
            ("wait", json!({ "minutes": jnum(mins), "then": then }))
        }
        "archive_row" => ("action", json!({ "action": "archive" })),
        "verify_email" => (
            "enrichment",
            json!({ "op": "email.verify", "input": fields_of(&m, &["email"]) }),
        ),
        "person_profile" => (
            "enrichment",
            json!({ "op": "person.profile", "input": fields_of(&m, &["linkedin_url"]) }),
        ),
        "latest_posts" | "social_activity" => {
            let mut input = json!({ "platform": "linkedin" });
            put(&mut input, "account", rv(&m, "linkedin_url"));
            (
                "enrichment",
                json!({ "op": if id == "latest_posts" { "social.latest" } else { "social.posts" }, "input": input }),
            )
        }
        "find_posts" => {
            let w = split_words(&b["text"], &[',']);
            if w.is_empty() {
                return Err("Type the words to look for".into());
            }
            let mut input = json!({ "platform": "linkedin" });
            put(&mut input, "account", rv(&m, "linkedin_url"));
            (
                "enrichment",
                json!({ "op": "social.posts", "input": input, "match_words": w }),
            )
        }
        "find_companies_col" => {
            if text.is_empty() {
                return Err("Describe the companies".into());
            }
            let l = numd(&f["limit"], 10.);
            let l = if l == 0. || l.is_nan() { 10. } else { l };
            (
                "enrichment",
                json!({ "op": "companies.find", "input": { "q": text, "limit": jnum(l.min(50.)) } }),
            )
        }
        "new_hires" => {
            let l = numd(&f["limit"], 10.);
            let l = if l == 0. || l.is_nan() { 10. } else { l };
            let mut input = json!({ "q": "joined in the last 90 days" });
            put(&mut input, "domain", rv(&m, "domain"));
            input["limit"] = jnum(l.min(25.));
            ("enrichment", json!({ "op": "people.find", "input": input }))
        }
        "personality" => {
            let title = if truthy(&m["title"]) {
                format!(", {},", ru(&m, "title"))
            } else {
                String::new()
            };
            let li = if truthy(&m["linkedin_url"]) {
                format!(" (LinkedIn: {})", ru(&m, "linkedin_url"))
            } else {
                String::new()
            };
            (
                "ai",
                json!({ "prompt": format!("Estimate how {}{title} likes to be sold to{li}. Say it is an estimate. Give their likely style (driver, analytical, amiable or expressive) and one tip for the first message.", ru(&m, "full_name")),
                "output_schema": { "type": "object", "properties": { "style": { "type": "string" }, "tip": { "type": "string" } }, "required": ["style", "tip"] } }),
            )
        }
        "similar_companies" => (
            "enrichment",
            json!({ "op": "companies.similar", "input": fields_of(&m, &["domain"]) }),
        ),
        "decision_maker" => {
            let mut input = fields_of(&m, &["domain"]);
            input["titles"] = if titles.is_empty() {
                json!(["Founder or CEO"])
            } else {
                json!(titles)
            };
            (
                "enrichment",
                json!({ "op": "decision_maker", "input": input }),
            )
        }
        "job_change" => {
            let mut input = fields_of(&m, &["full_name", "company"]);
            put(&mut input, "linkedin", rv(&m, "linkedin_url"));
            (
                "enrichment",
                json!({ "op": "signal.job_change", "input": input }),
            )
        }
        "hiring" => {
            let mut input = fields_of(&m, &["domain"]);
            input["roles"] = json!(["growth", "marketing", "sales", "operations"]);
            (
                "enrichment",
                json!({ "op": "hiring.signals", "input": input }),
            )
        }
        "funding" | "news" | "tech" => {
            let op = match id.as_str() {
                "funding" => "signal.funding",
                "news" => "signal.news",
                _ => "tech.stack",
            };
            (
                "enrichment",
                json!({ "op": op, "input": fields_of(&m, &["domain"]) }),
            )
        }
        "sig_ads" | "sig_traffic" => {
            let (k, d, op) = if id == "sig_ads" {
                ("min", 10., "signal.ads")
            } else {
                ("change", 30., "signal.traffic")
            };
            let n = numd(&f[k], d);
            let mut input = fields_of(&m, &["domain"]);
            input[k] = jnum(if n == 0. || n.is_nan() { d } else { n });
            ("enrichment", json!({ "op": op, "input": input }))
        }
        "sig_tech" => (
            "enrichment",
            json!({ "op": "tech.stack", "input": fields_of(&m, &["domain"]), "diff": true }),
        ),
        "sig_site" | "sig_jobs" | "sig_migration" | "sig_compliance" | "sig_rfp" => {
            let def: &[&str] = match id.as_str() {
                "sig_migration" => &[
                    "Salesforce",
                    "HubSpot",
                    "NetSuite",
                    "SAP",
                    "Dynamics",
                    "migration",
                ],
                "sig_compliance" => &["SOC 2", "ISO 27001", "HIPAA", "GDPR", "FedRAMP", "PCI"],
                "sig_rfp" => &["RFP", "RFI", "request for proposal", "tender"],
                _ => &[],
            };
            let where_: &[&str] = match id.as_str() {
                "sig_site" => &["site"],
                "sig_jobs" => &["jobs"],
                "sig_migration" => &["jobs", "news", "web"],
                "sig_compliance" => &["jobs", "news", "site"],
                _ => &["web"],
            };
            let words: Vec<String> = split_words(&f["words"], &[','])
                .into_iter()
                .take(12)
                .collect();
            let list: Vec<String> = if words.is_empty() {
                def.iter().map(|x| x.to_string()).collect()
            } else {
                words
            };
            if list.is_empty() {
                return Err("Say which words to look for".into());
            }
            if !truthy(&m["domain"]) && !truthy(&m["company"]) {
                return Err("Map a domain or company name".into());
            }
            let mut input = fields_of(&m, &["domain", "company"]);
            input["words"] = json!(list);
            input["where"] = json!(where_);
            (
                "enrichment",
                json!({ "op": "signal.words", "input": input }),
            )
        }
        "sig_complaints" => {
            let comp = ft("competitor");
            if comp.is_empty() {
                return Err("Name the competitor".into());
            }
            let words: Vec<String> = split_words(&f["words"], &[','])
                .into_iter()
                .take(12)
                .collect();
            let mut input = fields_of(&m, &["company"]);
            input["competitor"] = json!(comp);
            if !words.is_empty() {
                input["words"] = json!(words);
            }
            (
                "enrichment",
                json!({ "op": "signal.complaints", "input": input }),
            )
        }
        "sig_sec" => {
            let words: Vec<String> = split_words(&f["words"], &[','])
                .into_iter()
                .take(12)
                .collect();
            if words.is_empty() {
                return Err("Say which words to look for".into());
            }
            let mut input = fields_of(&m, &["domain"]);
            input["words"] = json!(words);
            ("enrichment", json!({ "op": "signal.sec", "input": input }))
        }
        "research" => {
            if text.is_empty() {
                return Err("Type the question to ask about each row".into());
            }
            let mut about = vec![];
            if truthy(&m["company"]) {
                about.push(ru(&m, "company"));
            }
            if truthy(&m["domain"]) {
                about.push(format!("({})", ru(&m, "domain")));
            }
            let about = about.join(" ");
            let tail = if about.is_empty() {
                String::new()
            } else {
                format!(" About {about}.")
            };
            (
                "research",
                json!({ "question": format!("{text}{tail} One sentence.") }),
            )
        }
        "icp_score" => {
            let mut ctx = json!({});
            for (k, v) in m.as_object().into_iter().flatten() {
                if truthy(v) {
                    ctx[k] = json!(r(&m, k));
                }
            }
            let also = re(r"^[a-z][a-z0-9_]{0,40}(\.[a-z0-9_]+)?$");
            for k in f["also"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|k| also.is_match(k))
            {
                ctx[k.replace('.', "_")] = json!(format!("{{{{{k}}}}}"));
            }
            let t = round(numd(&f["tiers"], 3.));
            let t = if t == 0. || t.is_nan() { 3. } else { t };
            (
                "judge",
                json!({ "question": format!("Does {{{{{}}}}} fit our ideal customer profile? Use the profile given.", js_string(&m["company"])), "context": ctx, "accept_above": 0.55, "reject_below": 0.35, "tiers": jnum(t.clamp(2., 5.)) }),
            )
        }
        "ai" => {
            if text.is_empty() {
                return Err("Say what your Claude should write".into());
            }
            let num_re = Regex::new("(?i)num").expect("re");
            let bool_re = Regex::new("(?i)yes|bool").expect("re");
            let outs: Vec<(String, &str)> = s(&f["outputs"])
                .split('\n')
                .map(super::super::toolkit::js::trim)
                .filter(|l| !l.is_empty())
                .map(|l| {
                    let mut p = l.split(':').map(super::super::toolkit::js::trim);
                    let n = p.next().unwrap_or("");
                    let t = p.next().unwrap_or("");
                    let n = snake_once(&n.to_lowercase());
                    (
                        n,
                        if num_re.is_match(t) {
                            "number"
                        } else if bool_re.is_match(t) {
                            "boolean"
                        } else {
                            "string"
                        },
                    )
                })
                .filter(|o| !o.0.is_empty())
                .take(8)
                .collect();
            let mut c = json!({ "prompt": text });
            if !outs.is_empty() {
                let mut props = Map::new();
                for (n, t) in &outs {
                    props.insert(n.clone(), json!({ "type": t }));
                }
                c["output_schema"] = json!({ "type": "object", "properties": props, "required": outs.iter().map(|o| o.0.clone()).collect::<Vec<_>>() });
            }
            ("ai", c)
        }
        "formula" => {
            if text.is_empty() {
                return Err("Write the formula".into());
            }
            ("formula", json!({ "expr": text }))
        }
        "merge" => {
            let list: Vec<Value> = b["merge"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|x| truthy(x))
                .cloned()
                .collect();
            if list.len() < 2 {
                return Err("Pick at least two columns".into());
            }
            let expr = list
                .iter()
                .map(|c| format!("({{{{{}}}}} || null)", js_string(c)))
                .collect::<Vec<_>>()
                .join(" || ");
            ("formula", json!({ "expr": expr, "merge": list }))
        }
        _ => return Err("Pick something to add".into()),
    };
    for (k, v) in extra.as_object().into_iter().flatten() {
        config[k] = v.clone();
    }
    let cond = b["run_condition"]
        .as_str()
        .map(super::super::toolkit::js::trim)
        .filter(|x| !x.is_empty());
    Ok(json!({ "key": key, "name": name, "kind": kind, "config": config, "run_condition": cond }))
}
/// `.replace(/[^a-z0-9]+/g, "_").replace(/^_|_$/g, "")` on a lower-cased name.
fn snake_once(x: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in x.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap {
                out.push('_');
                gap = false;
            }
            out.push(c);
        } else {
            gap = true;
        }
    }
    if gap {
        out.push('_');
    }
    let out = out.strip_prefix('_').unwrap_or(&out);
    out.strip_suffix('_').unwrap_or(out).to_string()
}

// ---- Estimate ------------------------------------------------------------------------------------------------------------
/// Per row, in dollars: (up to, usually).
fn typed_row_usd(t: &str, p: &Value) -> (f64, f64) {
    let check = p["check"]
        .as_str()
        .and_then(|c| wf::PHONE_CHECKS.iter().find(|x| x.0 == c))
        .map_or(0., |c| c.2);
    let (mut left, mut usual) = (1., 0.);
    for pr in wf::order(t, p) {
        let usd = pr["usd"].as_f64().unwrap_or(0.);
        let hit = left * pr["rate"].as_f64().unwrap_or(0.);
        usual += hit * (usd + check)
            + if pr["bills_miss"] == true {
                (left - hit) * usd
            } else {
                0.
            };
        left -= hit;
    }
    let cap = p["cap_usd"].as_f64().unwrap_or(0.);
    (cap, usual.min(cap))
}
/// The work-email waterfall a table's Work email column runs: find, then verify; valid and catch-all kept. ABM's
/// "Find N emails" runs this same one (with `agent`), so both find, check, refuse and charge alike.
pub fn work_email_config(input: Value) -> Value {
    json!({ "steps": [{ "op": "email.find", "input": input }], "verify": { "op": "email.verify", "input": { "email": "{{__value.email}}" }, "accept": ["valid", "catch_all"] } })
}
/// What one person's work email costs on this company's order for `agent` (outbound or abm): `(most, usual)` in
/// dollars, the table's own per-row price (the waterfall stops at `most`).
pub async fn work_email_usd(db: &PgPool, ws: &str, agent: &str) -> Result<(f64, f64)> {
    let mut c = work_email_config(json!({ "full_name": "{{full_name}}", "domain": "{{domain}}" }));
    c["agent"] = json!(agent);
    let prefs = column_prefs(db, ws, &c).await?;
    per_row_usd("waterfall", &c, &prefs)
}
pub fn per_row_usd(kind: &str, c: &Value, prefs: &Value) -> Result<(f64, f64)> {
    if kind == "waterfall"
        && let Some(t) = c["wtype"].as_str().filter(|_| truthy(&c["wtype"]))
    {
        return Ok(typed_row_usd(t, prefs));
    }
    Ok(match kind {
        "waterfall" => {
            let ver = wf::VERIFIERS
                .iter()
                .find(|v| prefs["verifier"] == v.key)
                .map_or(0.002, |v| v.usd);
            let (mut left, mut usual) = (1., 0.);
            for f in wf::effective_order(prefs) {
                let hit = left * f.rate;
                usual += hit
                    * (f.usd
                        + ver
                        + if truthy(&prefs["catch_all"]) {
                            wf::CATCH_ALL_USD * 0.2
                        } else {
                            0.
                        });
                left -= hit;
            }
            let cap = prefs["cap_usd"].as_f64().unwrap_or(0.);
            (cap, usual.min(cap))
        }
        "enrichment" => {
            let op = gtm_engine::registry::get_operation(&s(&c["op"]))?;
            // One search a title: more titles than people wanted can cost more.
            let titles = c["input"]["titles"]
                .as_array()
                .map_or(0., |t| t.len() as f64);
            let u = if c["op"] == "decision_maker" {
                op.usd * (titles / 3.).ceil().max(1.)
            } else {
                op.usd_for(&c["input"])
            };
            (u, u)
        }
        "research" => (
            gtm_engine::credits::RESEARCH_USD,
            gtm_engine::credits::RESEARCH_USD,
        ),
        "judge" => (
            gtm_engine::credits::JUDGE_USD,
            gtm_engine::credits::JUDGE_USD,
        ),
        _ => (0., 0.),
    })
}
fn agent_in(config: &Value) -> String {
    if config["agent"].is_null() {
        "outbound".into()
    } else {
        js_string(&config["agent"])
    }
}
/// Node `columnPrefs`: the column's own order, else the workspace's.
pub async fn column_prefs(db: &PgPool, ws: &str, config: &Value) -> Result<Value> {
    if let Some(t) = config["wtype"].as_str().filter(|t| !t.is_empty()) {
        let b = wf::get_prefs(db, ws, t, &agent_in(config)).await?;
        if !truthy(&config["prefs"]) {
            return Ok(b);
        }
        let mut m = b;
        for (k, v) in config["prefs"].as_object().into_iter().flatten() {
            m[k] = v.clone();
        }
        return Ok(wf::normalise_w(t, &m, true));
    }
    let base = wf::email_prefs(db, ws, &agent_in(config)).await?;
    Ok(if truthy(&config["prefs"]) {
        wf::explicit(&config["prefs"], Some(&base))
    } else {
        base
    })
}
/// Node `estimate`: `{ rows, up, usual, free }` in credits.
pub async fn estimate(
    db: &PgPool,
    ws: &str,
    kind: &str,
    config: &Value,
    rows: i64,
) -> Result<Value> {
    let prefs = if kind == "waterfall" {
        column_prefs(db, ws, config).await?
    } else {
        Value::Null
    };
    let (up, usual) = per_row_usd(kind, config, &prefs)?;
    Ok(
        json!({ "rows": rows, "up": jnum(cfu(up * rows as f64)), "usual": jnum(cfu(usual * rows as f64)), "free": up == 0. }),
    )
}

// ---- Which rows a run takes ---------------------------------------------------------------------------------------------
pub async fn rows_for(
    db: &PgPool,
    table: &str,
    col: uuid::Uuid,
    which: &str,
) -> Result<Vec<String>> {
    Ok(match which {
        "none" => vec![],
        "every" => sqlx::query_scalar("select id::text from rows where table_id::text = $1 order by position").bind(table).fetch_all(db).await?,
        "not_found" => sqlx::query_scalar("select c.row_id::text from cells c join rows r on r.id = c.row_id where c.column_id = $1 and c.status in ('no_result','error') order by r.position").bind(col).fetch_all(db).await?,
        _ => {
            let all: Vec<String> = sqlx::query_scalar("select r.id::text from rows r left join cells c on c.row_id = r.id and c.column_id = $2 where r.table_id::text = $1 and coalesce(c.status, 'empty') <> 'done' order by r.position")
                .bind(table).bind(col).fetch_all(db).await?;
            if which == "first10" { all.into_iter().take(10).collect() } else { all }
        }
    })
}
pub async fn count_for(
    db: &PgPool,
    table: &str,
    col: Option<uuid::Uuid>,
    which: &str,
) -> Result<i64> {
    match col {
        None => {
            let n = super::tbl::row_count(db, table).await?;
            Ok(match which {
                "first10" => n.min(10),
                "none" => 0,
                _ => n,
            })
        }
        Some(c) => Ok(rows_for(db, table, c, which).await?.len() as i64),
    }
}

// ---- Add, change providers, run settings ----------------------------------------------------------------------------------
async fn ws_of(db: &PgPool, table: &str) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("select workspace_id::text from tables where id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await?,
    )
}
/// The other table a built column points at must be the workspace's own; "Write to another table" can make a new one.
pub async fn resolve_tables(db: &PgPool, ws: &str, spec: &mut Value) -> Result<()> {
    if spec["kind"] == "link"
        && ws_of(db, &s(&spec["config"]["table_id"])).await?.as_deref() != Some(ws)
    {
        return say("Pick one of your tables");
    }
    if spec["config"]["action"] == "write_table" {
        if spec["config"]["table_id"] == "new" {
            let nn = &spec["config"]["new_name"];
            let name = if truthy(nn) {
                js_string(nn)
            } else {
                format!("{} · copy", s(&spec["name"]))
            };
            let id = gtm_engine::tables::create_table(db, ws, &cut(&name, 80), "imported").await?;
            spec["config"]["table_id"] = json!(id.to_string());
        } else if ws_of(db, &s(&spec["config"]["table_id"])).await?.as_deref() != Some(ws) {
            return say("Pick a table in this workspace");
        }
        if let Some(o) = spec["config"].as_object_mut() {
            o.remove("new_name");
        }
    }
    Ok(())
}
/// Tables a column can look in or write to: the workspace's own (not a play's run tables), with their columns.
pub async fn other_tables(db: &PgPool, ws: &str, not: Option<&str>) -> Result<Vec<Value>> {
    let ts: Vec<(String, String)> = sqlx::query_as("select id::text, name from tables where workspace_id::text = $1 and id::text <> coalesce($2, '00000000-0000-0000-0000-000000000000') and play_run_id is null and deleted_at is null and (brief->>'sandbox_of') is null order by created_at desc limit 50")
        .bind(ws).bind(not).fetch_all(db).await?;
    let mut out = vec![];
    for (id, name) in ts {
        let c: Vec<Value> = cols(db, &id)
            .await?
            .iter()
            .map(|c| json!({ "key": c.key, "name": c.name }))
            .collect();
        out.push(json!({ "id": id, "name": name, "columns": c }));
    }
    Ok(out)
}
pub async fn agent_of(db: &PgPool, table: &str) -> Result<&'static str> {
    let e: Option<Option<String>> =
        sqlx::query_scalar("select entity_type from tables where id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await?;
    Ok(match e.flatten().as_deref() {
        Some("abm_accounts" | "abm_people") => "abm",
        _ => "outbound",
    })
}
async fn icp_titles(db: &PgPool, ws: &str) -> Result<Vec<String>> {
    let st = super::settings::get_settings(db, ws).await?;
    Ok(super::tbl::strs(&st["icp"]["titles"]))
}
/// The ICP a score column judges against: the one picked, else the one from Setup.
async fn icp_for(db: &PgPool, ws: &str, id: &Value) -> Result<String> {
    if truthy(id) {
        let list = super::icps::list_icps(db, ws, false).await?;
        if let Some(r) = list.iter().find(|i| i["id"] == *id) {
            return Ok(format!("{}: {}", s(&r["name"]), icp_words(&r["fields"])));
        }
    }
    let st = super::settings::get_settings(db, ws).await?;
    Ok(icp_words(&st["icp"]))
}
fn join(v: &Value) -> String {
    v.as_array()
        .map(|a| a.iter().map(js_string).collect::<Vec<_>>().join(", "))
        .unwrap_or_default()
}
fn nonempty(v: &Value) -> bool {
    v.as_array().is_some_and(|a| !a.is_empty())
}
pub fn icp_words(i: &Value) -> String {
    let mut p = vec![];
    if truthy(&i["offer"]) {
        p.push(format!("We sell: {}.", s(&i["offer"])));
    }
    if nonempty(&i["industries"]) {
        p.push(format!("Industries: {}.", join(&i["industries"])));
    }
    if i.get("employees_min").is_some() {
        let max = if num(&i["employees_max"]) >= 100000. {
            "any number of".to_string()
        } else {
            js_string(&i["employees_max"])
        };
        p.push(format!(
            "Size: {} to {max} employees.",
            js_string(&i["employees_min"])
        ));
    }
    if nonempty(&i["countries"]) {
        p.push(format!("Countries: {}.", join(&i["countries"])));
    }
    if nonempty(&i["titles"]) {
        p.push(format!("Buyers: {}.", join(&i["titles"])));
    }
    if nonempty(&i["never"]) {
        p.push(format!("Never: {}.", join(&i["never"])));
    }
    if p.is_empty() {
        "No ICP written yet: judge on general B2B fit.".into()
    } else {
        p.join(" ")
    }
}
/// The choices a column was made with, kept on it so Edit column reopens them.
fn form_of(b: &Value) -> Value {
    let mut o = b.as_object().cloned().unwrap_or_default();
    for k in ["table_id", "action", "run", "cap_credits"] {
        o.remove(k);
    }
    Value::Object(o)
}
fn add_icp(spec: &mut Value, icp: String) {
    if !spec["config"]["context"].is_object() {
        spec["config"]["context"] = json!({});
    }
    spec["config"]["context"]["icp"] = json!(icp);
}
fn spec_of(v: &Value) -> gtm_engine::tables::ColumnSpec {
    gtm_engine::tables::ColumnSpec {
        key: s(&v["key"]),
        name: s(&v["name"]),
        kind: s(&v["kind"]),
        config: v["config"].clone(),
        run_condition: v["run_condition"].as_str().map(str::to_owned),
    }
}

pub async fn add_by_hand(db: &PgPool, ws: &str, table: &str, b: &Value) -> Result<Value> {
    let existing: Vec<String> = cols(db, table).await?.into_iter().map(|c| c.key).collect();
    let titles = icp_titles(db, ws).await?;
    let mut spec =
        build_spec(b, &existing, &titles, agent_of(db, table).await?).map_err(Error::Say)?;
    if b["item"] == "icp_score" {
        add_icp(&mut spec, icp_for(db, ws, &b["fields"]["icp"]).await?);
    }
    if spec["config"]["spawn"].is_object() {
        let id = super::tabletools::child_table(db, ws, table, &s(&spec["name"])).await?;
        spec["config"]["spawn"]["table_id"] = json!(id);
    }
    resolve_tables(db, ws, &mut spec).await?;
    spec["config"]["_form"] = form_of(b);
    let col = gtm_engine::tables::add_column(db, table, &spec_of(&spec)).await?;
    if col.kind == "wait" {
        for k in col.config["then"]
            .as_array()
            .into_iter()
            .flatten()
            .map(js_string)
        {
            let Some(c) = cols(db, table).await?.into_iter().find(|x| x.key == k) else {
                continue;
            };
            let w = format!("!!{{{{{}}}}}", col.key);
            let cur = c.run_condition.clone().unwrap_or_default();
            if !cur.contains(&w) {
                let next = if cur.is_empty() {
                    w
                } else {
                    format!("({cur}) && {w}")
                };
                gtm_engine::tables::update_column(
                    db,
                    table,
                    &k,
                    &json!({ "run_condition": next }),
                    true,
                )
                .await?;
            }
        }
    }
    let ids = rows_for(db, table, col.id, &run_which(&b["run"], "none")).await?;
    let run = if ids.is_empty() {
        None
    } else {
        Some(
            super::tbl::run(db, table, std::slice::from_ref(&col.key), "ui", Some(&ids))
                .await?
                .0,
        )
    };
    let mut out = json!({ "key": col.key, "name": col.name, "ran": ids.len(), "run_id": run });
    if spec["config"]["spawn"].is_object() {
        out["people_table"] = spec["config"]["spawn"]["table_id"].clone();
    }
    Ok(out)
}
pub fn run_which(v: &Value, d: &str) -> String {
    if v.is_null() { d.into() } else { js_string(v) }
}

/// A column's own provider order (or back to the workspace's with null). Found values stay; optionally re-run misses.
pub async fn set_providers(
    db: &PgPool,
    ws: &str,
    table: &str,
    key: &str,
    prefs: &Value,
    rerun: &str,
) -> Result<Value> {
    let Some(col) = cols(db, table)
        .await?
        .into_iter()
        .find(|c| c.key == key)
        .filter(|c| c.kind == "waterfall")
    else {
        return say("Only waterfall columns have providers");
    };
    let t = col.config["wtype"]
        .as_str()
        .filter(|t| !t.is_empty())
        .map(str::to_owned);
    let agent = agent_in(&col.config);
    let next = if !truthy(prefs) {
        None
    } else if let Some(t) = &t {
        let mut m = wf::get_prefs(db, ws, t, &agent).await?;
        for (k, v) in prefs.as_object().into_iter().flatten() {
            m[k] = v.clone();
        }
        Some(wf::normalise_w(t, &m, true))
    } else {
        Some(wf::explicit(
            prefs,
            Some(&wf::email_prefs(db, ws, &agent).await?),
        ))
    };
    if let Some(n) = &next
        && n["mode"] == "custom"
        && !n[if t.is_some() { "providers" } else { "finders" }]
            .as_array()
            .is_some_and(|a| a.iter().any(|f| f["on"] == true))
    {
        return say("Switch on at least one provider, or choose Automatic");
    }
    let mut rest = col.config.clone();
    if let Some(o) = rest.as_object_mut() {
        o.remove("prefs");
    }
    if let Some(n) = &next {
        rest["prefs"] = n.clone();
    }
    gtm_engine::tables::update_column(db, table, key, &json!({ "config": rest }), true).await?;
    let ids = rows_for(db, table, col.id, rerun).await?;
    let run = if ids.is_empty() {
        None
    } else {
        Some(
            super::tbl::run(db, table, &[key.to_string()], "ui", Some(&ids))
                .await?
                .0,
        )
    };
    let shown = match (&next, &t) {
        (Some(n), _) => n.clone(),
        (None, Some(t)) => wf::get_prefs(db, ws, t, &agent).await?,
        (None, None) => wf::email_prefs(db, ws, &agent).await?,
    };
    Ok(json!({ "prefs": shown, "own": next.is_some(), "ran": ids.len(), "run_id": run }))
}

pub async fn set_run_settings(db: &PgPool, table: &str, key: &str, st: &Value) -> Result<Value> {
    let Some(col) = cols(db, table)
        .await?
        .into_iter()
        .find(|c| c.key == key)
        .filter(|c| c.kind != "input")
    else {
        return say("That column is gone");
    };
    let mut config = if col.config.is_object() {
        col.config.clone()
    } else {
        json!({})
    };
    let has = |k: &str| st.get(k).is_some();
    let o = config.as_object_mut().expect("object");
    if has("auto_run") {
        if truthy(&st["auto_run"]) {
            o.insert("auto_run".into(), json!(true));
        } else {
            o.remove("auto_run");
        }
    }
    if has("region") && col.kind == "waterfall" {
        if ["auto", "na", "eu", "latam", "apac", "mea"].contains(&js_string(&st["region"]).as_str())
        {
            o.insert("region".into(), st["region"].clone());
        } else {
            o.remove("region");
        }
    }
    if has("refresh_days") {
        let d = round(numd(&st["refresh_days"], 0.));
        if d > 0. && col.kind != "action" {
            o.insert("refresh_days".into(), jnum(d.clamp(1., 365.)));
        } else {
            o.remove("refresh_days");
        }
    }
    if has("refresh_at") {
        if o.get("refresh_days").is_some_and(truthy) && truthy(&st["refresh_at"]) {
            let mut at = at_of(&st["refresh_at"]);
            if o.get("refresh_at").is_some_and(|a| truthy(&a["paused"])) {
                at["paused"] = json!(true);
            }
            o.insert("refresh_at".into(), at);
        } else {
            o.remove("refresh_at");
        }
    }
    if !o.get("refresh_days").is_some_and(truthy) {
        o.remove("refresh_at");
    }
    if has("rerun_on_change") {
        if truthy(&st["rerun_on_change"]) && col.kind != "action" {
            o.insert("rerun_on_change".into(), json!(true));
        } else {
            o.remove("rerun_on_change");
        }
    }
    let mut patch = json!({ "config": config });
    let mut keep = true;
    if has("run_condition") {
        let c = st["run_condition"]
            .as_str()
            .map(super::super::toolkit::js::trim)
            .filter(|x| !x.is_empty())
            .map(str::to_owned);
        keep = c == col.run_condition;
        patch["run_condition"] = json!(c);
    }
    gtm_engine::tables::update_column(db, table, key, &patch, keep).await?;
    Ok(json!({ "ok": true }))
}

/// The table's Auto-run switch: sets every step column (not actions) and is kept on the table for columns added later.
pub async fn set_table_auto_run(db: &PgPool, table: &str, on: bool) -> Result<Value> {
    sqlx::query("update tables set brief = coalesce(brief, '{}'::jsonb) || jsonb_build_object('auto_run', $2::boolean) where id::text = $1")
        .bind(table).bind(on).execute(db).await?;
    for c in cols(db, table).await? {
        if c.kind == "input" || c.kind == "action" {
            continue;
        }
        let mut config = if c.config.is_object() {
            c.config.clone()
        } else {
            json!({})
        };
        if on {
            config["auto_run"] = json!(true);
        } else if let Some(o) = config.as_object_mut() {
            o.remove("auto_run");
        }
        gtm_engine::tables::update_column(db, table, &c.key, &json!({ "config": config }), true)
            .await?;
    }
    Ok(json!({ "auto_run": on }))
}

/// Run one column from its header's ▶: rows without a value, every row, or the rows named.
pub async fn run_column(
    db: &PgPool,
    table: &str,
    key: &str,
    which: &str,
    row_ids: &[String],
) -> Result<Value> {
    let Some(col) = cols(db, table)
        .await?
        .into_iter()
        .find(|c| c.key == key)
        .filter(|c| c.kind != "input")
    else {
        return say("That column has nothing to run");
    };
    let ids = if row_ids.is_empty() {
        rows_for(db, table, col.id, which).await?
    } else {
        row_ids.to_vec()
    };
    if ids.is_empty() {
        return say("Every row already has a value");
    }
    let (run_id, _) = super::tbl::run(db, table, &[key.to_string()], "ui", Some(&ids)).await?;
    Ok(json!({ "ran": ids.len(), "run_id": run_id }))
}

/// Columns marked "Run on new rows automatically" start on rows just added.
pub async fn auto_run(db: &PgPool, table: &str, row_ids: &[String]) -> Result<()> {
    if row_ids.is_empty() {
        return Ok(());
    }
    let keys: Vec<String> = cols(db, table)
        .await?
        .into_iter()
        .filter(|c| c.kind != "input" && truthy(&c.config["auto_run"]))
        .map(|c| c.key)
        .collect();
    if !keys.is_empty() {
        super::tbl::run(db, table, &keys, "auto", Some(row_ids)).await?;
    }
    Ok(())
}

// ---- Coverage ------------------------------------------------------------------------------------------------------------
pub async fn coverage(db: &PgPool, table: &str, key: &str) -> Result<Value> {
    let Some(col) = cols(db, table).await?.into_iter().find(|c| c.key == key) else {
        return say("Unknown column");
    };
    let cells: Vec<(String, String, Option<Value>, Option<f64>)> = sqlx::query_as("select row_id::text, status, value->'data', cost_usd::float8 from cells where column_id = $1")
        .bind(col.id).fetch_all(db).await?;
    let total = super::tbl::row_count(db, table).await?;
    let mut slices: Vec<(String, i64, f64, Vec<String>)> = vec![];
    let mut checks = Map::new();
    let (mut not_found, mut nf_usd, mut skipped) = (0i64, 0., 0i64);
    let mut nf_rows = vec![];
    let bump = |checks: &mut Map<String, Value>, k: &str| {
        let n = checks.get(k).and_then(Value::as_i64).unwrap_or(0) + 1;
        checks.insert(k.into(), json!(n));
    };
    for (row, status, d, usd) in cells {
        let d = d.unwrap_or(Value::Null);
        let usd = usd.unwrap_or(0.);
        match status.as_str() {
            "done" => {
                let chain = d["chain"].as_array().cloned().unwrap_or_default();
                let finder = chain
                    .iter()
                    .rev()
                    .find(|x| !truthy(&x["verify"]) && x["result"] == "found");
                let k = if col.kind == "waterfall" {
                    finder
                        .map(|f| f["provider"].clone())
                        .filter(|p| !p.is_null())
                        .map_or("Not recorded".into(), |p| js_string(&p))
                } else {
                    "Found".into()
                };
                match slices.iter_mut().find(|x| x.0 == k) {
                    Some(x) => {
                        x.1 += 1;
                        x.2 += usd;
                        x.3.push(row);
                    }
                    None => slices.push((k, 1, usd, vec![row])),
                }
                if truthy(&d["verified"]) {
                    bump(&mut checks, &js_string(&d["verified"]));
                }
            }
            "no_result" | "error" => {
                not_found += 1;
                nf_usd += usd;
                nf_rows.push(row);
                if d["chain"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| s(&x["result"]).contains("dropped")))
                {
                    bump(&mut checks, "dropped");
                }
            }
            "skipped" => skipped += 1,
            _ => {}
        }
    }
    let found: i64 = slices.iter().map(|x| x.1).sum();
    let ran = found + not_found;
    let spent: f64 = slices.iter().map(|x| x.2).sum::<f64>() + nf_usd;
    slices.sort_by_key(|x| std::cmp::Reverse(x.1));
    let sl: Vec<Value> = slices
        .iter()
        .map(|(name, n, usd, rows)| json!({ "name": name, "rows": n, "pct": if ran > 0 { jnum(*n as f64 / ran as f64) } else { json!(0) }, "credits": jnum(cfu(*usd)), "row_ids": rows }))
        .collect();
    Ok(json!({
        "key": key, "name": col.name, "kind": col.kind, "total": total, "ran": ran, "found": found, "not_found": not_found, "skipped": skipped,
        "not_run": (total - ran - skipped).max(0), "slices": sl, "not_found_rows": nf_rows, "not_found_credits": jnum(cfu(nf_usd)),
        "credits": jnum(cfu(spent)), "per_found": if found > 0 { jnum(((cfu(spent) / found as f64) * 1e4).round() / 1e4) } else { Value::Null }, "checks": checks,
    }))
}

// ---- What each item costs a row, and which are already in the table -----------------------
const ITEM_OP: &[(&str, &str)] = &[
    ("sig_ads", "signal.ads"),
    ("sig_traffic", "signal.traffic"),
    ("sig_tech", "tech.stack"),
    ("sig_site", "signal.words"),
    ("sig_jobs", "signal.words"),
    ("sig_migration", "signal.words"),
    ("sig_compliance", "signal.words"),
    ("sig_rfp", "signal.words"),
    ("sig_complaints", "signal.complaints"),
    ("sig_sec", "signal.sec"),
    ("headcount", "company.headcount"),
    ("web_traffic", "domain.traffic"),
    ("open_roles", "company.jobs"),
    ("domain_emails", "domain.emails"),
    ("email_pattern", "email.pattern"),
    ("scrape_page", "web.scrape"),
    ("verify_email", "email.verify"),
    ("person_profile", "person.profile"),
    ("latest_posts", "social.latest"),
    ("similar_companies", "companies.similar"),
    ("decision_maker", "decision_maker"),
    ("job_change", "signal.job_change"),
    ("hiring", "hiring.signals"),
    ("funding", "signal.funding"),
    ("news", "signal.news"),
    ("tech", "tech.stack"),
    ("find_people", "people.at_company"),
];
pub fn item_op(id: &str) -> Option<&'static str> {
    ITEM_OP.iter().find(|x| x.0 == id).map(|x| x.1)
}
async fn item_price(db: &PgPool, ws: &str, i: &Value, agent: &str) -> Value {
    let id = s(&i["id"]);
    let spec = if let Some(w) = i["waterfall"].as_str() {
        Some((
            "waterfall",
            if w == "email" {
                json!({ "agent": agent })
            } else {
                json!({ "wtype": w, "agent": agent })
            },
        ))
    } else if let Some(op) = item_op(&id) {
        Some(("enrichment", json!({ "op": op, "input": { "limit": 3 } })))
    } else if id == "research" || id == "read_file" {
        Some(("research", json!({})))
    } else if id == "icp_score" {
        Some(("judge", json!({})))
    } else {
        None
    };
    let Some((kind, config)) = spec else {
        return json!({ "usual": 0, "up": 0 });
    };
    let prefs = if kind == "waterfall" {
        column_prefs(db, ws, &config).await.unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    match per_row_usd(kind, &config, &prefs) {
        Ok((up, usual)) => {
            let per = |usd: f64| jnum(round(usd / credit_usd() * 10.) / 10.);
            json!({ "usual": per(usual), "up": per(up) })
        }
        Err(_) => json!({ "usual": 0, "up": 0 }),
    }
}
async fn present_items(db: &PgPool, table: &str) -> Result<Vec<String>> {
    let mut out: Vec<String> = vec![];
    let mut add = |x: String| {
        if !out.contains(&x) {
            out.push(x)
        }
    };
    for c in cols(db, table).await? {
        match c.kind.as_str() {
            "waterfall" => add(match c.config["wtype"].as_str() {
                Some(t) if !t.is_empty() => t.to_string(),
                _ => "work_email".into(),
            }),
            "enrichment" => {
                if let Some((id, _)) = ITEM_OP.iter().find(|x| c.config["op"] == x.1) {
                    add(id.to_string())
                }
            }
            "research" => add("research".into()),
            "ai" => add("ai".into()),
            "judge" => add("icp_score".into()),
            _ => {}
        }
    }
    Ok(out)
}

pub async fn panel_data(db: &PgPool, ws: &str, table: &str) -> Result<Value> {
    let options = map_options(db, table).await?;
    let agent = agent_of(db, table).await?;
    let per100 = |usd: f64| jnum(cfu(usd * 100.));
    let rows = super::tbl::row_count(db, table).await?;
    let steps: Vec<String> = cols(db, table)
        .await?
        .into_iter()
        .filter(|c| c.kind != "input" && c.kind != "action")
        .map(|c| c.key)
        .collect();
    let tables: Vec<(String, String)> = sqlx::query_as("select id::text, name from tables where workspace_id::text = $1 and id::text <> $2 and play_run_id is null and deleted_at is null and (brief->>'sandbox_of') is null order by created_at desc limit 50")
        .bind(ws).bind(table).fetch_all(db).await?;
    let mut tl = vec![];
    for (id, name) in tables {
        let c: Vec<Value> = cols(db, &id)
            .await?
            .iter()
            .map(|c| json!({ "key": c.key, "name": c.name }))
            .collect();
        tl.push(json!({ "id": id, "name": name, "columns": c }));
    }
    let mut catalog = vec![];
    for i in CATALOG.iter() {
        let mut x = i.clone();
        x["inputs"] = json!(
            i["inputs"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|inp| {
                    let mut o = inp.clone();
                    if let Some(m) = o.as_object_mut() {
                        m.remove("guess");
                        m.remove("fields");
                    }
                    o
                })
                .collect::<Vec<_>>()
        );
        x["guess"] = guess_mapping(i, &options);
        x["price"] = item_price(db, ws, i, agent).await;
        catalog.push(x);
    }
    let email = wf::email_prefs(db, ws, agent).await?;
    let mut providers = json!({ "email": {
        "workspace": email,
        "finders": wf::finders_json(),
        "verifiers": wf::VERIFIERS.iter().map(|v| json!({ "key": v.key, "name": v.name, "credits_per_100": per100(v.usd) })).collect::<Vec<_>>(),
        "cap_credits": jnum(cfu(email["cap_usd"].as_f64().unwrap_or(0.))),
    } });
    for t in wf::WTYPES {
        providers[*t] = wf::typed_providers(db, ws, t, agent).await?;
    }
    Ok(
        json!({ "rows": rows, "options": options, "agent": agent, "steps": steps, "tables": tl, "catalog": catalog, "present": present_items(db, table).await?, "providers": providers }),
    )
}

// ---- Formula from words ----
fn demo_formula(w: &str, keys: &[String]) -> Option<String> {
    let find = |p: &str| {
        keys.iter()
            .find(|k| Regex::new(p).expect("re").is_match(k))
            .cloned()
    };
    type Guess<'a> = Box<dyn Fn() -> Option<String> + 'a>;
    let tests: [(&str, Guess); 5] = [
        (
            "(?i)first name",
            Box::new(|| {
                find("full_name|^name$|contact")
                    .map(|n| format!("String({{{{{n}}}}} || '').split(' ')[0]"))
            }),
        ),
        (
            "(?i)last name",
            Box::new(|| {
                find("full_name|^name$")
                    .map(|n| format!("String({{{{{n}}}}} || '').split(' ').slice(1).join(' ')"))
            }),
        ),
        (
            "(?i)domain.*(from|of).*email|email.*domain",
            Box::new(|| {
                find("email").map(|e| format!("String({{{{{e}}}}} || '').split('@')[1] || ''"))
            }),
        ),
        (
            "(?i)(size|band|bucket).*(employee|people|headcount)|(employee|headcount).*(size|band|bucket)",
            Box::new(|| {
                find("employee|headcount|size").map(|e| format!("Number({{{{{e}}}}}) >= 200 ? 'Large' : Number({{{{{e}}}}}) >= 50 ? 'Mid' : 'Small'"))
            }),
        ),
        (
            "(?i)upper ?case|capital",
            Box::new(|| {
                keys.first()
                    .map(|k| format!("String({{{{{k}}}}} || '').toUpperCase()"))
            }),
        ),
    ];
    for (p, f) in tests {
        if Regex::new(p).expect("re").is_match(w)
            && let Some(e) = f()
        {
            return Some(e);
        }
    }
    None
}
fn js_text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        v => super::super::toolkit::js::string(v),
    }
}
pub async fn formula_from_words(db: &PgPool, table: &str, words: &Value) -> Result<Value> {
    let w = super::super::toolkit::js::trim(&s(words)).to_string();
    if w.is_empty() {
        return say("Say what the formula should work out");
    }
    let keys: Vec<String> = cols(db, table).await?.into_iter().map(|c| c.key).collect();
    let expr = if super::writer_mock() {
        match demo_formula(&w, &keys) {
            Some(e) => e,
            None => {
                return say(
                    "Writing is off: connect your AI in Settings › Your AI to write formulas from words (without it, only a few are known: first name, last name, email domain, size band)",
                );
            }
        }
    } else {
        let out = super::write_or_extract(&format!("Write ONE JavaScript expression for a spreadsheet formula. Refer to a column as {{{{key}}}} (keys: {}). Values can be empty: guard with || ''. No statements, no semicolons, no functions with side effects. The formula should: {w}", keys.join(", ")), Some(&json!({ "expr": "string" })), &json!({})).await?;
        let e = if out["expr"].is_null() {
            &out["text"]
        } else {
            &out["expr"]
        };
        let e = super::super::toolkit::js::trim(&s(e)).to_string();
        e.strip_suffix(';').unwrap_or(&e).to_string()
    };
    let sample: Vec<uuid::Uuid> = sqlx::query_scalar(
        "select id from rows where table_id::text = $1 order by position limit 3",
    )
    .bind(table)
    .fetch_all(db)
    .await?;
    let mut tried = vec![];
    for r in sample {
        let vals = gtm_engine::tables::row_values(db, &r.to_string()).await?;
        match gtm_engine::template::eval_formula(&expr, &vals) {
            Ok(v) => tried.push(js_text(&v)),
            Err(e) => {
                return say(format!(
                    "The formula didn't work on your rows: {}",
                    cut(&e.to_string(), 100)
                ));
            }
        }
    }
    Ok(json!({ "expr": expr, "tried": tried }))
}

// ---- Columns you fill by hand ------------------------------------------------------------
pub const MANUAL_TYPES: &[(&str, &str)] = &[
    ("text", "Text"),
    ("number", "Number"),
    ("date", "Date"),
    ("url", "URL"),
    ("image", "Image URL"),
    ("richtext", "Rich text"),
    ("file", "File"),
    ("checkbox", "Checkbox"),
    ("select", "Single select"),
    ("multiselect", "Multi-select"),
];
pub async fn add_manual(db: &PgPool, table: &str, b: &Value) -> Result<Value> {
    let t = js_string(&b["type"]);
    let (ty, label) = MANUAL_TYPES
        .iter()
        .find(|x| x.0 == t)
        .copied()
        .unwrap_or(MANUAL_TYPES[0]);
    let typed = cut(super::super::toolkit::js::trim(&s(&b["name"])), 60);
    let name = if typed.is_empty() {
        label.to_string()
    } else {
        typed
    };
    let all = cols(db, table).await?;
    let mut base = snake(&name);
    if base.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        base = format!("c_{base}");
    }
    if base.is_empty() {
        base = "column".into();
    }
    let mut key = base.clone();
    let mut n = 2;
    while all.iter().any(|c| c.key == key) {
        key = format!("{base}_{n}");
        n += 1;
    }
    let mut config = json!({ "manual": true, "type": ty });
    if ty == "select" || ty == "multiselect" {
        let mut opts: Vec<String> = vec![];
        for o in b["options"].as_array().into_iter().flatten() {
            let o = super::super::toolkit::js::trim(&js_string(o)).to_string();
            if !o.is_empty() && !opts.contains(&o) {
                opts.push(o);
            }
        }
        opts.truncate(50);
        config["options"] = json!(opts);
    }
    let col = gtm_engine::tables::add_column(
        db,
        table,
        &gtm_engine::tables::ColumnSpec {
            key: key.clone(),
            name: name.clone(),
            kind: "input".into(),
            config,
            run_condition: None,
        },
    )
    .await?;
    if !b["at"].is_null() && num(&b["at"]).is_finite() {
        let at = num(&b["at"]).max(0.) as i32;
        sqlx::query("update columns set position = position + 1 where table_id::text = $1 and position >= $2 and id <> $3").bind(table).bind(at).bind(col.id).execute(db).await?;
        sqlx::query("update columns set position = $2 where id = $1")
            .bind(col.id)
            .bind(at)
            .execute(db)
            .await?;
    }
    Ok(json!({ "key": key, "name": name }))
}

/// Type into a cell. Columns that re-run on change follow.
pub async fn set_cell(
    db: &PgPool,
    table: &str,
    row: &str,
    key: &str,
    value: &Value,
) -> Result<Value> {
    let Some(col) = cols(db, table).await?.into_iter().find(|c| c.key == key) else {
        return say("That column is gone");
    };
    let row_id = uuid::Uuid::parse_str(row).map_err(|_| Error::Say("That row is gone".into()))?;
    if col.kind != "input" {
        let text = super::super::toolkit::js::trim(&s(value)).to_string();
        sqlx::query("insert into cells (row_id, column_id, table_id, status, value, column_version, payer, locked) values ($1,$2,$3,'done',$4,$5,'included',true) on conflict (row_id, column_id) do update set status = 'done', value = $4, locked = true, updated_at = now()")
            .bind(row_id).bind(col.id).bind(col.table_id).bind(json!({ "display": text, "data": { "text": text, "edited": true } })).bind(col.version).execute(db).await?;
        let _ =
            super::tabletools::on_changed(db, table, &[row.to_string()], &[key.to_string()], &[])
                .await;
        return Ok(json!({ "display": text }));
    }
    let ok: Option<uuid::Uuid> =
        sqlx::query_scalar("select id from rows where id = $1 and table_id = $2")
            .bind(row_id)
            .bind(col.table_id)
            .fetch_optional(db)
            .await?;
    if ok.is_none() {
        return say("That row is gone");
    }
    let t = col.config["type"].as_str().unwrap_or("");
    let options: Vec<String> = super::tbl::strs(&col.config["options"]);
    let mut data = value.clone();
    if t == "number" {
        let v: String = s(value)
            .chars()
            .filter(|c| *c != ',' && *c != ' ')
            .collect();
        data = if v.is_empty() {
            Value::Null
        } else {
            jnum(num(&json!(v)))
        };
        if !data.is_null() && data.as_f64().is_none_or(f64::is_nan) {
            return say("Type a number");
        }
    }
    if t == "checkbox" {
        data = json!(truthy(value));
    }
    if t == "select" && truthy(&data) && !options.contains(&js_string(&data)) {
        return say("Pick one of the options");
    }
    if t == "multiselect" {
        let raw: Vec<String> = match value.as_array() {
            Some(a) => a.iter().map(js_string).collect(),
            None => s(value).split(',').map(str::to_owned).collect(),
        };
        let list: Vec<String> = raw
            .iter()
            .map(|x| super::super::toolkit::js::trim(x).to_string())
            .filter(|x| !x.is_empty())
            .collect();
        if list.iter().any(|x| !options.contains(x)) {
            return say("Pick from the options");
        }
        let mut uniq: Vec<String> = vec![];
        for x in list {
            if !uniq.contains(&x) {
                uniq.push(x);
            }
        }
        data = if uniq.is_empty() {
            Value::Null
        } else {
            json!(uniq)
        };
    }
    if (t == "url" || t == "image")
        && truthy(&data)
        && !Regex::new("(?i)^https?://")
            .expect("re")
            .is_match(&js_string(&data))
    {
        data = json!(format!(
            "https://{}",
            super::super::toolkit::js::trim(&js_string(&data))
        ));
    }
    if t == "file" && truthy(&data) && (!data.is_object() || !truthy(&data["key"])) {
        return say("Upload a file");
    }
    let display = if data.is_null() || data == "" {
        String::new()
    } else if t == "checkbox" {
        if truthy(&data) {
            "Yes".into()
        } else {
            "No".into()
        }
    } else if t == "multiselect" {
        super::tbl::strs(&data).join(", ")
    } else if t == "file" {
        if data["name"].is_null() {
            "File".into()
        } else {
            js_string(&data["name"])
        }
    } else {
        js_string(&data)
    };
    let status = if display.is_empty() && t != "checkbox" {
        "empty"
    } else {
        "done"
    };
    sqlx::query("insert into cells (row_id, column_id, table_id, status, value, column_version, payer) values ($1,$2,$3,$4,$5,$6,'included') on conflict (row_id, column_id) do update set status = $4, value = $5, updated_at = now()")
        .bind(row_id).bind(col.id).bind(col.table_id).bind(status).bind(json!({ "display": display, "data": data })).bind(col.version).execute(db).await?;
    let _ =
        super::tabletools::on_changed(db, table, &[row.to_string()], &[key.to_string()], &[]).await;
    Ok(json!({ "display": display }))
}

pub async fn rename_column(db: &PgPool, table: &str, key: &str, name: &Value) -> Result<Value> {
    let n = cut(super::super::toolkit::js::trim(&s(name)), 60);
    if n.is_empty() {
        return say("Name the column");
    }
    gtm_engine::tables::update_column(db, table, key, &json!({ "name": n }), true).await?;
    Ok(json!({ "name": n }))
}
pub async fn clear_column(db: &PgPool, table: &str, key: &str) -> Result<Value> {
    let Some(col) = cols(db, table).await?.into_iter().find(|c| c.key == key) else {
        return say("That column is gone");
    };
    let r = sqlx::query("update cells set status = 'empty', value = null, error = null, updated_at = now() where column_id = $1 and not locked")
        .bind(col.id).execute(db).await?;
    Ok(json!({ "cleared": r.rows_affected() }))
}

/// Change a column made by hand: same choices as adding, the key stays; found values stay unless re-run.
pub async fn edit_by_hand(
    db: &PgPool,
    ws: &str,
    table: &str,
    key: &str,
    b: &Value,
) -> Result<Value> {
    let all = cols(db, table).await?;
    let Some(col) = all.iter().find(|c| c.key == key).cloned() else {
        return say("That column is gone");
    };
    let existing: Vec<String> = all
        .iter()
        .filter(|c| c.key != key)
        .map(|c| c.key.clone())
        .collect();
    let titles = icp_titles(db, ws).await?;
    let mut spec =
        build_spec(b, &existing, &titles, agent_of(db, table).await?).map_err(Error::Say)?;
    if b["item"] == "icp_score" {
        add_icp(&mut spec, icp_for(db, ws, &b["fields"]["icp"]).await?);
    }
    resolve_tables(db, ws, &mut spec).await?;
    let mut config = spec["config"].clone();
    for k in ["saved_id", "inputs", "step", "spawn"] {
        if let Some(v) = col.config.get(k) {
            config[k] = v.clone();
        }
    }
    config["_form"] = form_of(b);
    gtm_engine::tables::update_column(
        db,
        table,
        key,
        &json!({ "name": spec["name"], "config": config, "run_condition": spec["run_condition"] }),
        false,
    )
    .await?;
    let ran = if b["rerun"] == "all" {
        run_column(db, table, key, "every", &[])
            .await
            .map(|r| r["ran"].as_i64().unwrap_or(0))
            .unwrap_or(0)
    } else {
        0
    };
    Ok(json!({ "key": key, "name": spec["name"], "ran": ran }))
}
/// A copy of a column, right after it (values aren't copied; run it to fill).
pub async fn duplicate_column(db: &PgPool, table: &str, key: &str) -> Result<Value> {
    let all = cols(db, table).await?;
    let Some(col) = all.iter().find(|c| c.key == key) else {
        return say("That column is gone");
    };
    let mut k = format!("{key}_copy");
    let mut i = 2;
    while all.iter().any(|c| c.key == k) {
        k = format!("{key}_copy_{i}");
        i += 1;
    }
    let mut config = col.config.clone();
    if let Some(o) = config.as_object_mut() {
        o.remove("spawn");
        o.remove("step");
    }
    let name = format!("{} (copy)", col.name);
    let added = gtm_engine::tables::add_column(
        db,
        table,
        &gtm_engine::tables::ColumnSpec {
            key: k.clone(),
            name: name.clone(),
            kind: col.kind.clone(),
            config,
            run_condition: col.run_condition.clone(),
        },
    )
    .await?;
    sqlx::query("update columns set position = position + 1 where table_id::text = $1 and position > $2 and id <> $3").bind(table).bind(col.position).bind(added.id).execute(db).await?;
    sqlx::query("update columns set position = $2 where id = $1")
        .bind(added.id)
        .bind(col.position + 1)
        .execute(db)
        .await?;
    Ok(json!({ "key": k, "name": name }))
}

/// Try a column on one row without saving. Actions aren't tested here (they would send).
pub async fn test_by_hand(
    db: &PgPool,
    data: Option<&gtm_providers::Providers>,
    ws: &str,
    table: &str,
    b: &Value,
) -> Result<Value> {
    let existing: Vec<String> = cols(db, table).await?.into_iter().map(|c| c.key).collect();
    let titles = icp_titles(db, ws).await?;
    let mut spec =
        build_spec(b, &existing, &titles, agent_of(db, table).await?).map_err(Error::Say)?;
    if spec["kind"] == "action" {
        return say(
            "Actions send for real: try them in a sandbox (table ⋯ › Try changes in a sandbox)",
        );
    }
    if truthy(&spec["config"]["spawn"]) {
        return say("Find people makes rows in another table: try it in a sandbox");
    }
    if b["item"] == "icp_score" {
        add_icp(&mut spec, icp_for(db, ws, &b["fields"]["icp"]).await?);
    }
    let n = numd(&b["test_row"], 1.) - 1.;
    let off = if n.is_nan() {
        0
    } else {
        n.clamp(0., 99.) as i64
    };
    let row: Option<uuid::Uuid> = sqlx::query_scalar("select id from rows where table_id::text = $1 and archived_at is null order by position limit 1 offset $2")
        .bind(table).bind(off).fetch_optional(db).await?;
    let Some(row) = row else {
        return say("Add a row first");
    };
    let values = gtm_engine::tables::row_values(db, &row.to_string()).await?;
    let cond = spec["run_condition"].as_str().map(str::to_owned);
    if let Some(c) = &cond
        && !gtm_engine::template::truthy(Some(c), &values)
    {
        return Ok(
            json!({ "status": "skipped", "display": "Skipped: its condition doesn't hold on row 1", "credits": 0 }),
        );
    }
    let kind = s(&spec["kind"]);
    let fake = ColumnRecord {
        id: uuid::Uuid::parse_str("00000000-0000-4000-8000-000000000000").expect("uuid"),
        table_id: uuid::Uuid::parse_str(table).unwrap_or_default(),
        key: s(&spec["key"]),
        name: s(&spec["name"]),
        depends_on: gtm_engine::template::step_refs(&kind, &spec["config"], cond.as_deref()),
        kind,
        config: spec["config"].clone(),
        run_condition: cond,
        position: 0,
        version: 1,
    };
    let engine = match data {
        Some(p) => gtm_engine::executor::Engine::live(db.clone(), p.clone()),
        None => gtm_engine::executor::Engine::mock(db.clone()),
    }
    .with_writer(crate::b::ai::cell_writer());
    let wsid = uuid::Uuid::parse_str(ws).map_err(|_| Error::Say("Unknown workspace".into()))?;
    let mut o = gtm_engine::data::CallOptions::new(wsid);
    o.row_id = Some(row);
    let out = engine.execute(&fake, &values, &o).await?;
    let out = serde_json::to_value(&out).unwrap_or_default();
    let cost = out["cost"]
        .as_f64()
        .or_else(|| out["cost_usd"].as_f64())
        .unwrap_or(0.);
    Ok(
        json!({ "status": out["status"], "display": out["display"], "data": out["data"], "error": out["error"], "credits": if cost > 0. { jnum(cfu(cost)) } else { json!(0) } }),
    )
}

/// Formula preview: the expression on the first rows, nothing saved.
pub async fn formula_preview(db: &PgPool, table: &str, expr: &str, limit: i64) -> Result<Value> {
    let rows: Vec<uuid::Uuid> = sqlx::query_scalar("select id from rows where table_id::text = $1 and archived_at is null order by position limit $2")
        .bind(table).bind(limit.min(200)).fetch_all(db).await?;
    let mut out = Map::new();
    for r in rows {
        let vals = gtm_engine::tables::row_values(db, &r.to_string()).await?;
        let v = match gtm_engine::template::eval_formula(expr, &vals) {
            Ok(v) => match &v {
                Value::Null => String::new(),
                Value::Object(_) | Value::Array(_) => v.to_string(),
                v => js_text(v),
            },
            Err(e) => format!("Error: {}", cut(&e.to_string(), 60)),
        };
        out.insert(r.to_string(), json!(v));
    }
    Ok(json!({ "values": out }))
}
