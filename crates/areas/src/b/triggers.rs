//! Agent triggers (the app's `pipeline/b/triggers.ts`). A trigger = an event (a CRM deal created, moved
//! stage, won, lost; a form or webhook; a reply to the company's outreach; a page that changed), filters (stages, a
//! minimum amount, which CRM; a field's text; the reply's kind), and what to do: run a playbook, or ask an agent with the
//! event in the ask. CRM events come from a database trigger on wh.deals; `triggers.match` (database only) pairs each new
//! event with the switched-on triggers, once per pair, under each trigger's daily cap, and starts the work paying from
//! the trigger's budget. Every run says what started it.
//!
//! What needs the agents' router (Test with the last event, Send a test, `trigger.ask`) lives with the actions in the
//! server crate; everything else is here.
use super::jobs::{Opts, enqueue};
use super::{Error, R, ViewQuery, iso, js_ms, now_iso, same};
use crate::toolkit::js;
use crate::wh::store::stringify;
use chrono::{DateTime, Utc};
use regex::{Regex, RegexBuilder};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use std::sync::LazyLock;

// ---- words -----------------------------------------------------------------------------------------------------------

/// The events a trigger can wait for, in the words the screens show.
pub const EVENTS: &[(&str, &str)] = &[
    ("crm.deal.created", "A new deal"),
    ("crm.deal.stage", "A deal moves stage"),
    ("crm.deal.won", "A deal is won"),
    ("crm.deal.lost", "A deal is lost"),
    ("webhook", "A form or webhook"),
    ("reply", "A reply comes in"),
    ("page.changed", "A page changes"),
];
/// The reply inbox's kinds (the app's pipeline/outbound/replies.ts), in the words the filter shows.
pub const REPLY_KINDS: &[(&str, &str)] = &[
    ("interested", "Interested"),
    ("meeting", "Wants a meeting"),
    ("more_info", "Wants more info"),
    ("price", "Asks the price"),
    ("wrong_person", "Wrong person"),
    ("not_now", "Not now"),
    ("no", "No"),
    ("opt_out", "Opted out"),
    ("ooo", "Out of office"),
    ("left", "Left the company"),
    ("other", "Needs a look"),
];
const APPS: &[(&str, &str)] = &[
    ("instantly", "Instantly"),
    ("smartlead", "Smartlead"),
    ("heyreach", "HeyReach"),
    ("webhook", "your tool"),
    ("outbound", "Outbound"),
];
/// The agents a trigger can ask, by their full names.
pub const AGENT_NAMES: &[(&str, &str)] = &[
    ("chief", "Chief of staff"),
    ("search", "Search & AI answers"),
    ("abm", "ABM"),
    ("outbound", "Outbound"),
    ("linkedin", "LinkedIn"),
    ("newsletter", "Newsletter"),
    ("creatives", "Creatives"),
    ("pr", "PR & Media"),
    ("ads", "Ads"),
];
const SOURCES: &[(&str, &str)] = &[("hubspot", "HubSpot"), ("zoho", "Zoho CRM")];

/// `TABLE[k]` (own keys only: the app's object lookups also find `Object.prototype`'s names, a quirk not copied).
pub fn word(table: &[(&str, &'static str)], k: &str) -> Option<&'static str> {
    table.iter().find(|(x, _)| *x == k).map(|(_, v)| *v)
}
pub fn event_words(k: &str) -> Option<&'static str> {
    word(EVENTS, k)
}
pub fn reply_kind(k: &str) -> Option<&'static str> {
    word(REPLY_KINDS, k)
}
pub fn agent_name(k: &str) -> Option<&'static str> {
    word(AGENT_NAMES, k)
}

// ---- JavaScript object helpers -----------------------------------------------------------------------------------------

/// `v?.[k]` (Null when missing or `v` isn't an object).
pub fn at<'a>(v: &'a Value, k: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    v.as_object().and_then(|m| m.get(k)).unwrap_or(&NULL)
}
/// A JavaScript array index ("0", "12"; not "01" or "-1").
fn is_index(k: &str) -> bool {
    !k.is_empty()
        && k.bytes().all(|b| b.is_ascii_digit())
        && (k == "0" || !k.starts_with('0'))
        && k.parse::<u64>().is_ok_and(|n| n < u64::from(u32::MAX))
}
/// An object's entries in JavaScript's order: array indexes first (ascending), then the other keys as they came.
pub fn js_entries(m: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let mut idx: Vec<(&String, &Value)> = m.iter().filter(|(k, _)| is_index(k)).collect();
    idx.sort_by_key(|(k, _)| k.parse::<u64>().unwrap_or(0));
    idx.extend(m.iter().filter(|(k, _)| !is_index(k)));
    idx
}
/// A map rebuilt in JavaScript's key order.
fn js_ordered(m: Map<String, Value>) -> Map<String, Value> {
    js_entries(&m)
        .into_iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}
/// `v.toLowerCase()` for text.
fn lower(s: &str) -> String {
    s.to_lowercase()
}

// ---- stage names, money, the event's line ------------------------------------------------------------------------------

/// HubSpot keeps stage ids; the names come from its pipelines (saved by the sync). Zoho's stages are names already.
/// `Object.assign({}, ...Object.values(doc))`, in JavaScript's key order.
pub async fn stage_names(db: &PgPool, company: &str) -> R<Map<String, Value>> {
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'crm_stages'",
    )
    .bind(company)
    .fetch_optional(db)
    .await?;
    Ok(merge_names(doc.as_ref().unwrap_or(&Value::Null)))
}
fn merge_names(doc: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(d) = doc.as_object() else {
        return out;
    };
    for (_, part) in js_entries(d) {
        match part {
            Value::Object(m) => {
                for (k, v) in js_entries(m) {
                    out.insert(k.clone(), v.clone());
                }
            }
            Value::String(s) => {
                for (i, c) in s.chars().enumerate() {
                    out.insert(i.to_string(), Value::String(c.to_string()));
                }
            }
            Value::Array(a) => {
                for (i, x) in a.iter().enumerate() {
                    out.insert(i.to_string(), x.clone());
                }
            }
            _ => {}
        }
    }
    js_ordered(out)
}
/// `stageOf(names, s)`: the stage's name, else the stage as it is ("" for none).
fn stage_of(names: &Map<String, Value>, s: &Value) -> String {
    if !js::truthy(s) {
        return String::new();
    }
    let k = js::string(s);
    match names.get(&k) {
        Some(v) if !v.is_null() => js::string(v),
        _ => k,
    }
}
/// `money(n, cur)`: "$24,000", "EUR 9,000", "" for none.
fn money(n: &Value, cur: &Value) -> String {
    if n.is_null() {
        return String::new();
    }
    let c = if js::truthy(cur) && js::string(cur) != "USD" {
        format!("{} ", js::string(cur))
    } else {
        "$".into()
    };
    format!("{c}{}", js::locale(js::round(js::to_number(n))))
}
/// "example.com/pricing" for a page's address (else the address, else "A page").
fn page_where(url: &Value) -> String {
    let raw = if url.is_null() {
        String::new()
    } else {
        js::string(url)
    };
    match url::Url::parse(&raw) {
        Ok(u) => {
            let host = u.host_str().unwrap_or("");
            let host = host.strip_prefix("www.").unwrap_or(host);
            let path = u.path();
            format!("{host}{}", path.strip_suffix('/').unwrap_or(path))
        }
        Err(_) if url.is_null() => "A page".into(),
        Err(_) => raw,
    }
}
/// `[a, b].filter(Boolean).join(", ")` over values.
fn join_truthy(parts: &[&Value]) -> String {
    parts
        .iter()
        .filter(|v| js::truthy(v))
        .map(|v| js::string(v))
        .collect::<Vec<_>>()
        .join(", ")
}
/// `a || b`.
fn or<'a>(a: &'a Value, b: &'a Value) -> &'a Value {
    if js::truthy(a) { a } else { b }
}

/// "Acme Corp moved to Demo booked ($24,000, HubSpot)".
pub fn event_line(kind: &str, source: &str, d: &Value, names: &Map<String, Value>) -> String {
    if kind == "page.changed" {
        let first = at(d, "added")
            .get(0)
            .filter(|v| !v.is_null())
            .or_else(|| at(d, "removed").get(0))
            .cloned()
            .unwrap_or(Value::Null);
        let n = at(at(d, "counts"), "added").as_f64().unwrap_or(0.)
            + at(at(d, "counts"), "removed").as_f64().unwrap_or(0.);
        let first_part = if js::truthy(&first) {
            let f = js::string(&first);
            let f = if f.encode_utf16().count() > 70 {
                format!("{}…", js::slice(&f, 70))
            } else {
                f
            };
            let added = at(d, "added").as_array().is_some_and(|a| !a.is_empty());
            format!(": “{f}” {}", if added { "added" } else { "removed" })
        } else {
            String::new()
        };
        let more = if n > 1. {
            format!(" (+{} more)", js::num_str(n - 1.))
        } else {
            String::new()
        };
        return format!("{} changed{first_part}{more}", page_where(at(d, "url")));
    }
    let test = if js::truthy(at(d, "test")) {
        "Test: "
    } else {
        ""
    };
    let sj = at(d, "subject");
    let who = join_truthy(&[
        or(at(sj, "name"), at(sj, "email")),
        or(at(sj, "company"), at(sj, "domain")),
    ]);
    if kind == "reply" {
        let intent = match at(d, "intent") {
            Value::Null => "other".to_owned(),
            v => js::string(v),
        };
        let app = match at(d, "app") {
            Value::Null => source.to_owned(),
            v => js::string(v),
        };
        return format!(
            "{test}{}: {} replied ({})",
            reply_kind(&intent).unwrap_or("Reply"),
            if who.is_empty() { "someone" } else { &who },
            word(APPS, &app).unwrap_or(source)
        );
    }
    if kind == "webhook" {
        let n = at(d, "fields").as_object().map_or(0, Map::len);
        return format!(
            "{test}{}",
            if who.is_empty() {
                format!("Webhook with {n} fields")
            } else {
                format!("Form from {who}")
            }
        );
    }
    let deal = if js::truthy(at(d, "name")) {
        js::string(at(d, "name"))
    } else {
        "A deal".into()
    };
    let amt = money(at(d, "amount"), at(d, "currency"));
    let place = word(SOURCES, source).unwrap_or(source);
    let tail = format!(
        " ({})",
        [amt.as_str(), place]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let stage = at(d, "stage");
    match kind {
        "crm.deal.created" => format!(
            "New deal: {deal}{}{tail}",
            if js::truthy(stage) {
                format!(" in {}", stage_of(names, stage))
            } else {
                String::new()
            }
        ),
        "crm.deal.won" => format!("{deal} was won{tail}"),
        "crm.deal.lost" => format!("{deal} was lost{tail}"),
        _ => format!(
            "{deal} moved to {}{}{tail}",
            stage_of(names, stage),
            if js::truthy(at(d, "from")) {
                format!(" from {}", stage_of(names, at(d, "from")))
            } else {
                String::new()
            }
        ),
    }
}

/// Does the event pass the trigger's filters? (`id` is the trigger's: a form or page event belongs to one trigger.)
pub fn passes(
    id: &str,
    event: &str,
    filters: &Value,
    kind: &str,
    source: &str,
    d: &Value,
    names: &Map<String, Value>,
) -> bool {
    if event != kind {
        return false;
    }
    let f = filters;
    let trig = at(d, "trigger");
    let contains = at(f, "contains");
    if kind == "webhook" {
        if trig.as_str() != Some(id) {
            return false;
        }
        if js::truthy(contains) {
            let want = lower(&js::string(contains));
            let empty = Map::new();
            let fields = at(d, "fields").as_object().unwrap_or(&empty);
            let field = at(f, "field");
            let vals: Vec<&Value> = if js::truthy(field) {
                let fl = lower(&js::string(field));
                fields
                    .iter()
                    .filter(|(k, _)| {
                        let kl = lower(k);
                        kl == fl || kl.ends_with(&format!(".{fl}"))
                    })
                    .map(|(_, v)| v)
                    .collect()
            } else {
                fields.values().collect()
            };
            if !vals.iter().any(|v| lower(&js::string(v)).contains(&want)) {
                return false;
            }
        }
        return true;
    }
    if kind == "page.changed" {
        if trig.as_str() != Some(id) {
            return false;
        }
        if js::truthy(contains) {
            let want = lower(&js::string(contains));
            return [at(d, "added"), at(d, "removed")]
                .iter()
                .filter_map(|v| v.as_array())
                .flatten()
                .any(|l| lower(&js::string(l)).contains(&want));
        }
        return true;
    }
    if kind == "reply" {
        if js::truthy(trig) && trig.as_str() != Some(id) {
            return false;
        }
        let intent = match at(d, "intent") {
            Value::Null => "other".to_owned(),
            v => js::string(v),
        };
        return match at(f, "intents").as_array() {
            Some(a) if !a.is_empty() => a.iter().any(|x| x.as_str() == Some(intent.as_str())),
            _ => true,
        };
    }
    let src = at(f, "source");
    if js::truthy(src) && src.as_str() != Some(source) {
        return false;
    }
    let min = at(f, "minAmount");
    if !min.is_null() {
        let amount = match at(d, "amount") {
            Value::Null => 0.,
            v => js::to_number(v),
        };
        // NaN on either side fails, as in JavaScript.
        if amount
            .partial_cmp(&js::to_number(min))
            .is_none_or(|o| o.is_lt())
        {
            return false;
        }
    }
    if let Some(stages) = at(f, "stages").as_array().filter(|a| !a.is_empty()) {
        let st = match at(d, "stage") {
            Value::Null => String::new(),
            v => js::string(v),
        };
        let label = lower(&stage_of(names, &Value::String(st.clone())));
        if !stages.iter().any(|x| {
            let x = js::string(x);
            x == st || lower(&x) == label
        }) {
            return false;
        }
    }
    true
}

// ---- the company's triggers --------------------------------------------------------------------------------------------

/// One trigger as saved.
#[derive(Debug, Clone)]
pub struct Trigger {
    pub id: String,
    pub name: String,
    pub event: String,
    pub filters: Value,
    /// `{ kind: "playbook", id }` or `{ kind: "ask", agent, say }`.
    pub then: Value,
    pub daily_cap: i32,
    pub budget_id: Option<String>,
    pub enabled: bool,
    pub enabled_at: Option<DateTime<Utc>>,
}

/// The company's triggers, oldest first.
pub async fn triggers_of(db: &PgPool, company: &str) -> R<Vec<Trigger>> {
    let rows = sqlx::query(
        "select id, name, event, filters, then_do, daily_cap, budget_id, enabled, enabled_at from agent_triggers where company_id = $1::uuid order by created_at",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Trigger {
            id: r.get("id"),
            name: r.get("name"),
            event: r.get("event"),
            filters: r
                .get::<Option<Value>, _>("filters")
                .unwrap_or_else(|| json!({})),
            then: r.get("then_do"),
            daily_cap: r.get("daily_cap"),
            budget_id: r.get("budget_id"),
            enabled: r.get("enabled"),
            enabled_at: r.get("enabled_at"),
        })
        .collect())
}
/// One trigger by id.
pub async fn trigger_of(db: &PgPool, company: &str, id: &str) -> R<Option<Trigger>> {
    Ok(triggers_of(db, company)
        .await?
        .into_iter()
        .find(|t| t.id == id))
}

/// What a save asks for (the app's `Partial<Trigger>`).
#[derive(Debug, Clone)]
pub struct SaveIn {
    pub id: Option<String>,
    pub name: String,
    pub event: String,
    pub filters: Value,
    pub then: Value,
    /// `b.dailyCap` as a JavaScript number (None: 20).
    pub daily_cap: Option<f64>,
    pub budget_id: Option<String>,
    pub enabled: bool,
}
impl SaveIn {
    /// A saved trigger, to save again (the switch on its row).
    pub fn from_trigger(t: &Trigger, enabled: bool) -> Self {
        SaveIn {
            id: Some(t.id.clone()),
            name: t.name.clone(),
            event: t.event.clone(),
            filters: t.filters.clone(),
            then: t.then.clone(),
            daily_cap: Some(f64::from(t.daily_cap)),
            budget_id: t.budget_id.clone(),
            enabled,
        }
    }
}

/// `Date.now().toString(36)`.
pub fn radix36(mut n: u64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = vec![];
    loop {
        out.push(D[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}
/// A new trigger's id: `trg_<base36 ms><3 random base36>`.
pub fn new_id() -> String {
    let b = crate::abm_linkedin::util::rand_bytes::<3>();
    let tail: String = b
        .iter()
        .map(|x| char::from(b"0123456789abcdefghijklmnopqrstuvwxyz"[(*x % 36) as usize]))
        .collect();
    format!(
        "trg_{}{tail}",
        radix36(u64::try_from(chrono::Utc::now().timestamp_millis()).unwrap_or(0))
    )
}

/// Save a trigger (new or changed). Plain errors (`Error::Other`) are the app's thrown `Error`s.
pub async fn save_trigger(db: &PgPool, company: &str, by: &str, b: &SaveIn) -> R<String> {
    let name = js::slice(js::trim(&b.name), 80);
    if name.is_empty() {
        return Err(Error::Other("Name the trigger".into()));
    }
    if b.event.is_empty() || event_words(&b.event).is_none() {
        return Err(Error::Other("Pick what happens".into()));
    }
    let t = &b.then;
    let kind = at(t, "kind").as_str().unwrap_or("");
    let missing = match kind {
        "playbook" => !js::truthy(at(t, "id")),
        "ask" => {
            agent_name(at(t, "agent").as_str().unwrap_or("")).is_none()
                || js::trim(&say_of(at(t, "say"))).is_empty()
        }
        _ => true,
    };
    if !t.is_object() || missing {
        return Err(Error::Other("Say what should happen then".into()));
    }
    if kind == "playbook" {
        let ok: Option<i32> =
            sqlx::query_scalar("select 1 from playbooks where company_id = $1::uuid and id = $2")
                .bind(company)
                .bind(js::string(at(t, "id")))
                .fetch_optional(db)
                .await?;
        if ok.is_none() {
            return Err(Error::Other("That playbook is gone".into()));
        }
    }
    if let Some(bid) = b.budget_id.as_deref().filter(|x| !x.is_empty()) {
        let ok: Option<i32> = sqlx::query_scalar(
            "select 1 from spend_budgets where id = $1 and company_id = $2::uuid and deleted_at is null",
        )
        .bind(bid)
        .bind(company)
        .fetch_optional(db)
        .await?;
        if ok.is_none() {
            return Err(Error::Other("That budget is gone".into()));
        }
    }
    let f = clean_filters(&b.event, &b.filters)?;
    let then = if kind == "playbook" {
        json!({ "kind": "playbook", "id": at(t, "id") })
    } else {
        json!({ "kind": "ask", "agent": at(t, "agent"), "say": js::trim(&say_of(at(t, "say"))) })
    };
    let r = js::round(b.daily_cap.unwrap_or(20.));
    let cap = if r.is_nan() || r == 0. {
        20.
    } else {
        r.clamp(1., 500.)
    };
    let id =
        b.id.clone()
            .filter(|x| !x.is_empty())
            .unwrap_or_else(new_id);
    sqlx::query(
        "insert into agent_triggers (company_id, id, name, event, filters, then_do, daily_cap, budget_id, enabled, created_by, enabled_at) values ($1::uuid,$2,$3,$4,$5::jsonb,$6::jsonb,$7,$8,$9,$10, case when $9 then now() end)
           on conflict (company_id, id) do update set name = $3, event = $4, filters = $5::jsonb, then_do = $6::jsonb, daily_cap = $7, budget_id = $8, enabled = $9, updated_at = now(),
             enabled_at = case when $9 and not agent_triggers.enabled then now() when $9 then agent_triggers.enabled_at end",
    )
    .bind(company)
    .bind(&id)
    .bind(&name)
    .bind(&b.event)
    .bind(stringify(&Value::Object(f.clone())))
    .bind(stringify(&then))
    .bind(cap as i32)
    .bind(b.budget_id.as_deref())
    .bind(b.enabled)
    .bind(by)
    .execute(db)
    .await?;
    if b.event == "webhook" || b.event == "reply" {
        hook_url(db, company, &id, false).await?; // its address, made once
    }
    // A page: the first look right away (the baseline), when it's on and that page has no look yet.
    let url = f.get("url").and_then(Value::as_str).unwrap_or("");
    if b.event == "page.changed" && b.enabled && !url.is_empty() {
        let looked: Option<i32> = sqlx::query_scalar("select 1 from page_watches where company_id = $1::uuid and trigger_id = $2 and url = $3 and body is not null")
            .bind(company)
            .bind(&id)
            .bind(url)
            .fetch_optional(db)
            .await?;
        let open: Option<i32> = if looked.is_none() {
            sqlx::query_scalar("select 1 from jobs where company_id = $1::uuid and kind = 'pages.check' and state in ('queued', 'running') and input->>'triggerId' = $2")
                .bind(company)
                .bind(&id)
                .fetch_optional(db)
                .await?
        } else {
            None
        };
        if looked.is_none() && open.is_none() {
            enqueue(
                db,
                company,
                "pages.check",
                &json!({ "triggerId": id, "payFrom": b.budget_id, "startedBy": format!("{name}: first look") }),
                Opts {
                    why: Some("event"),
                    many: true,
                    ..Default::default()
                },
            )
            .await?;
        }
    }
    Ok(id)
}
/// `String(say ?? "")`.
fn say_of(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
/// The filters as saved: only what the event uses, cleaned (the key order of the app's object).
fn clean_filters(event: &str, f: &Value) -> R<Map<String, Value>> {
    let mut out = Map::new();
    if let Some(st) = at(f, "stages").as_array().filter(|a| !a.is_empty()) {
        out.insert(
            "stages".into(),
            Value::Array(
                st.iter()
                    .take(20)
                    .map(|x| Value::String(js::string(x)))
                    .collect(),
            ),
        );
    }
    let min = at(f, "minAmount");
    if !min.is_null() && js::to_number(min) > 0. {
        out.insert("minAmount".into(), js::jnum(js::to_number(min)));
    }
    if let Some(s @ ("hubspot" | "zoho")) = at(f, "source").as_str() {
        out.insert("source".into(), json!(s));
    }
    if event == "page.changed" {
        out.insert("url".into(), json!(page_url_or_throw(at(f, "url"))?));
        if js::truthy(at(f, "paid")) {
            out.insert("paid".into(), json!(true));
        }
    }
    if event == "reply"
        && let Some(i) = at(f, "intents").as_array().filter(|a| !a.is_empty())
    {
        let mut seen: Vec<String> = vec![];
        for x in i.iter().map(js::string) {
            if reply_kind(&x).is_some() && !seen.contains(&x) {
                seen.push(x);
            }
        }
        out.insert("intents".into(), json!(seen));
    }
    if let Some(c) = at(f, "contains")
        .as_str()
        .map(js::trim)
        .filter(|c| !c.is_empty())
    {
        out.insert("contains".into(), json!(c));
        if let Some(fl) = at(f, "field")
            .as_str()
            .map(js::trim)
            .filter(|c| !c.is_empty())
        {
            out.insert("field".into(), json!(fl));
        }
    }
    Ok(out)
}
/// A page trigger's address as saved ("" when none); a bad one is refused.
fn page_url_or_throw(s: &Value) -> R<String> {
    let t = js::trim(&say_of(s)).to_owned();
    if t.is_empty() {
        return Ok(String::new());
    }
    let u = if HTTP_RE.is_match(&t) {
        t
    } else {
        format!("https://{t}")
    };
    let bad = || Error::Other("That page's address doesn't look right".into());
    let mut x = url::Url::parse(&u).map_err(|_| bad())?;
    let host = x.host_str().unwrap_or("").to_owned();
    if !host.contains('.') || DIGITS_DOTS.is_match(&host) || host.contains(':') {
        return Err(bad());
    }
    x.set_fragment(None);
    Ok(x.to_string())
}
static HTTP_RE: LazyLock<Regex> = LazyLock::new(|| {
    RegexBuilder::new(r"^https?://")
        .case_insensitive(true)
        .build()
        .expect("re")
});
static DIGITS_DOTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9.]+$").expect("re"));

/// On or off. It runs only on what happens after it's switched on (never a replay).
pub async fn set_enabled(db: &PgPool, company: &str, id: &str, on: bool) -> R<()> {
    sqlx::query("update agent_triggers set enabled = $3, enabled_at = case when $3 and not enabled then now() when $3 then enabled_at end, updated_at = now() where company_id = $1::uuid and id = $2")
        .bind(company)
        .bind(id)
        .bind(on)
        .execute(db)
        .await?;
    Ok(())
}
pub async fn delete_trigger(db: &PgPool, company: &str, id: &str) -> R<()> {
    sqlx::query("delete from agent_triggers where company_id = $1::uuid and id = $2")
        .bind(company)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

// ---- events ------------------------------------------------------------------------------------------------------------

/// A saved event.
#[derive(Debug, Clone)]
pub struct Event {
    pub id: String,
    pub kind: String,
    pub source: String,
    pub r#ref: String,
    pub data: Value,
    pub at: DateTime<Utc>,
}
fn event_of(r: &sqlx::postgres::PgRow) -> Event {
    Event {
        id: r.get("id"),
        kind: r.get("kind"),
        source: r.get("source"),
        r#ref: r.get("ref"),
        data: r.get("data"),
        at: r.get("at"),
    }
}
impl Event {
    pub fn line(&self, names: &Map<String, Value>) -> String {
        event_line(&self.kind, &self.source, &self.data, names)
    }
    pub fn passes(&self, t: &Trigger, names: &Map<String, Value>) -> bool {
        passes(
            &t.id,
            &t.event,
            &t.filters,
            &self.kind,
            &self.source,
            &self.data,
            names,
        )
    }
}
/// The newest 50 events of a kind.
pub async fn recent_events(db: &PgPool, company: &str, kind: &str) -> R<Vec<Event>> {
    let rows = sqlx::query("select id::text as id, kind, source, ref, data, at from trigger_events where company_id = $1::uuid and kind = $2 order by at desc limit 50")
        .bind(company)
        .bind(kind)
        .fetch_all(db)
        .await?;
    Ok(rows.iter().map(event_of).collect())
}
/// The newest event sent to one trigger's address.
pub async fn last_event_for(db: &PgPool, company: &str, kind: &str, id: &str) -> R<Option<Event>> {
    let r = sqlx::query("select id::text as id, kind, source, ref, data, at from trigger_events where company_id = $1::uuid and kind = $2 and data->>'trigger' = $3 order by id desc limit 1")
        .bind(company)
        .bind(kind)
        .bind(id)
        .fetch_optional(db)
        .await?;
    Ok(r.as_ref().map(event_of))
}

/// Who an event is about: the form's or reply's person, the deal's company.
pub async fn subject_for(db: &PgPool, company: &str, e: &Event) -> R<Option<Value>> {
    if matches!(e.kind.as_str(), "webhook" | "reply" | "page.changed") {
        let s = at(&e.data, "subject");
        return Ok((!s.is_null()).then(|| s.clone()));
    }
    deal_subject(db, company, e).await
}
/// A CRM deal's company (from the warehouse's account), so a playbook can work on it.
async fn deal_subject(db: &PgPool, company: &str, e: &Event) -> R<Option<Value>> {
    if !e.kind.starts_with("crm.") {
        return Ok(None);
    }
    let r = sqlx::query("select en.key, en.attrs->>'name' as name from wh.deals d join entities en on en.id = d.account_id where d.company_id = $1::uuid and d.source = $2 and d.external_id = $3")
        .bind(company)
        .bind(&e.source)
        .bind(&e.r#ref)
        .fetch_optional(db)
        .await?;
    Ok(r.map(|r| {
        let mut m = Map::new();
        m.insert("domain".into(), json!(r.get::<String, _>("key")));
        if let Some(n) = r.get::<Option<String>, _>("name").filter(|n| !n.is_empty()) {
            m.insert("company".into(), json!(n));
        }
        Value::Object(m)
    }))
}

/// "2 h ago" for a time.
pub fn ago(t: DateTime<Utc>) -> String {
    let m = js::round((chrono::Utc::now().timestamp_millis() - js_ms(t)) as f64 / 60_000.);
    if m < 2. {
        "just now".into()
    } else if m < 60. {
        format!("{} min ago", js::num_str(m))
    } else if m < 48. * 60. {
        format!("{} h ago", js::num_str(js::round(m / 60.)))
    } else {
        format!("{} days ago", js::num_str(js::round(m / 1440.)))
    }
}
/// “Interested” or “Wants a meeting”, else "any kind".
pub fn kinds_text(k: &Value) -> String {
    match k.as_array().filter(|a| !a.is_empty()) {
        Some(a) => a
            .iter()
            .map(|x| {
                let x = js::string(x);
                format!("“{}”", reply_kind(&x).unwrap_or(&x))
            })
            .collect::<Vec<_>>()
            .join(" or "),
        None => "any kind".into(),
    }
}

/// A trigger switched on in this company: one `triggers.match` job queued (one waits at a time).
pub async fn queue_if_on(db: &PgPool, company: &str) -> R<()> {
    let on: Option<i32> = sqlx::query_scalar(
        "select 1 from agent_triggers where company_id = $1::uuid and enabled limit 1",
    )
    .bind(company)
    .fetch_optional(db)
    .await?;
    if on.is_some() {
        sqlx::query("select pipeline.queue_trigger_match($1::uuid)")
            .bind(company)
            .execute(db)
            .await?;
    }
    Ok(())
}

// ---- matching (database only) ------------------------------------------------------------------------------------------

/// What `triggers.match` started.
pub struct Matched {
    pub note: String,
}
/// An event picked up later than this came in while the app was closed: it asks before it runs.
const LATE_HOURS: i64 = 24;

/// Queues one trigger's work for one event (a playbook's run or an agent's ask), paying from the trigger's budget. Its
/// row in trigger_runs is there already.
async fn start_run(
    db: &PgPool,
    c: &str,
    t: &Trigger,
    e: &Event,
    names: &Map<String, Value>,
) -> R<()> {
    let subject = subject_for(db, c, e).await?;
    let line = e.line(names);
    let playbook = at(&t.then, "kind").as_str() == Some("playbook");
    let mut input = Map::new();
    if playbook {
        input.insert("id".into(), at(&t.then, "id").clone());
        if let Some(s) = subject.as_ref().filter(|s| {
            js::truthy(at(s, "domain"))
                || js::truthy(at(s, "email"))
                || js::truthy(at(s, "company"))
        }) {
            input.insert("subject".into(), s.clone());
        }
    } else {
        input.insert("triggerId".into(), json!(t.id));
        input.insert("agent".into(), at(&t.then, "agent").clone());
        input.insert("say".into(), at(&t.then, "say").clone());
        input.insert("line".into(), json!(line));
        if e.kind == "page.changed" {
            let mut ls: Vec<String> = vec![];
            for (k, sign) in [("added", "+"), ("removed", "-")] {
                for l in at(&e.data, k).as_array().into_iter().flatten() {
                    ls.push(format!("{sign} {}", js::string(l)));
                }
            }
            input.insert("text".into(), json!(js::slice(&ls.join("\n"), 20_000)));
            input.insert("textIs".into(), json!("What changed (+ added, - removed)"));
        } else if js::truthy(at(&e.data, "text")) {
            input.insert("text".into(), at(&e.data, "text").clone());
            input.insert("textIs".into(), json!("Their reply"));
        } else if let Some(f) = at(&e.data, "fields").as_object().filter(|f| !f.is_empty()) {
            // Every field the webhook sent, as its filters see them.
            let ls: Vec<String> = f
                .iter()
                .map(|(k, v)| format!("{k}: {}", js::string(v)))
                .collect();
            input.insert("text".into(), json!(ls.join("\n")));
            input.insert("textIs".into(), json!("The fields sent"));
        }
    }
    input.insert("startedBy".into(), json!(format!("{}: {line}", t.name)));
    input.insert("payFrom".into(), json!(t.budget_id));
    let (job, _) = enqueue(
        db,
        c,
        if playbook {
            "playbook.run"
        } else {
            "trigger.ask"
        },
        &Value::Object(input),
        Opts {
            why: Some("event"),
            many: true,
            ..Default::default()
        },
    )
    .await?;
    sqlx::query("update trigger_runs set job_id = $4::uuid where company_id = $1::uuid and trigger_id = $2 and event_id = $3::bigint")
        .bind(c)
        .bind(&t.id)
        .bind(e.id.parse::<i64>().unwrap_or(0))
        .bind(&job)
        .execute(db)
        .await?;
    Ok(())
}
/// How many of the trigger's runs started in the last day.
async fn started_today(db: &PgPool, c: &str, id: &str) -> R<i32> {
    Ok(sqlx::query_scalar("select count(*)::int as n from trigger_runs where company_id = $1::uuid and trigger_id = $2 and state = 'started' and at > now() - interval '1 day'")
        .bind(c)
        .bind(id)
        .fetch_one(db)
        .await?)
}
/// Starts up to `most` of a trigger's events in `state` (oldest first). Each is claimed first, so never twice.
async fn start_kept(
    db: &PgPool,
    c: &str,
    t: &Trigger,
    state: &str,
    most: i64,
    names: &Map<String, Value>,
) -> R<i32> {
    let evs = sqlx::query("select e.id::text as id, e.kind, e.source, e.ref, e.data, e.at from trigger_runs r join trigger_events e on e.id = r.event_id where r.company_id = $1::uuid and r.trigger_id = $2 and r.state = $3 order by e.at, e.id limit $4")
        .bind(c)
        .bind(&t.id)
        .bind(state)
        .bind(most)
        .fetch_all(db)
        .await?;
    let mut n = 0;
    for e in evs.iter().map(event_of) {
        let mine = sqlx::query("update trigger_runs set state = 'started', note = $5, at = now() where company_id = $1::uuid and trigger_id = $2 and event_id = $3::bigint and state = $4")
            .bind(c)
            .bind(&t.id)
            .bind(e.id.parse::<i64>().unwrap_or(0))
            .bind(state)
            .bind(e.line(names))
            .execute(db)
            .await?
            .rows_affected();
        if mine == 0 {
            continue;
        }
        if let Err(err) = start_run(db, c, t, &e, names).await {
            put_back(db, c, t, &e, Some(state)).await?;
            return Err(err);
        }
        n += 1;
    }
    Ok(n)
}
/// A run that couldn't be queued: its row goes back to what it was (`None`: as if never matched), so it's tried again.
async fn put_back(db: &PgPool, c: &str, t: &Trigger, e: &Event, state: Option<&str>) -> R<()> {
    let sql = if state.is_some() {
        "update trigger_runs set state = $4 where company_id = $1::uuid and trigger_id = $2 and event_id = $3::bigint and job_id is null"
    } else {
        "delete from trigger_runs where company_id = $1::uuid and trigger_id = $2 and event_id = $3::bigint and job_id is null and $4::text is null"
    };
    sqlx::query(sql)
        .bind(c)
        .bind(&t.id)
        .bind(e.id.parse::<i64>().unwrap_or(0))
        .bind(state)
        .execute(db)
        .await?;
    Ok(())
}
/// One card for a trigger's events that came in while the app was closed: "3 came in … · Run them".
async fn ask_late(db: &PgPool, c: &str, t: &Trigger, names: &Map<String, Value>) -> R<()> {
    let rows = sqlx::query("select e.id::text as id, e.kind, e.source, e.ref, e.data, e.at from trigger_runs r join trigger_events e on e.id = r.event_id where r.company_id = $1::uuid and r.trigger_id = $2 and r.state = 'asked' order by e.at, e.id")
        .bind(c)
        .bind(&t.id)
        .fetch_all(db)
        .await?;
    let evs: Vec<Event> = rows.iter().map(event_of).collect();
    let Some(last) = evs.last() else {
        return Ok(());
    };
    let prefix = format!("trigger.late:{}:", t.id);
    let open: Option<String> = sqlx::query_scalar(
        "select id from needs_attention where company_id = $1::uuid and starts_with(id, $2) and grp <> 'done' limit 1",
    )
    .bind(c)
    .bind(&prefix)
    .fetch_optional(db)
    .await?;
    let mut sub = evs
        .iter()
        .take(3)
        .map(|e| e.line(names))
        .collect::<Vec<_>>()
        .join("; ");
    if evs.len() > 3 {
        sub += &format!("; and {} more", evs.len() - 3);
    }
    // What a yes starts, and the most it can cost. Neither kind of work makes a paid search: an agent's answer is one
    // question to the company's own AI, a playbook works on who the event is about, and a paid action either proposes
    // is its own card with its own price.
    let n = evs.len();
    sub += &format!(
        "\nRuns {} now{}. Most it can cost: $0 in searches{}. Anything paid asks you first, with its price.",
        if n == 1 {
            "it".into()
        } else {
            format!("all {n}")
        },
        if n as i64 > i64::from(t.daily_cap) {
            format!(", more than its usual {} a day", t.daily_cap)
        } else {
            String::new()
        },
        if at(&t.then, "kind").as_str() == Some("playbook") {
            String::new()
        } else {
            format!(
                ", plus {n} {} to your own AI",
                if n == 1 { "question" } else { "questions" }
            )
        }
    );
    let agent = at(&t.then, "agent").as_str().unwrap_or("chief").to_owned();
    crate::sent::ask(
        db,
        c,
        &crate::sent::Ask {
            id: &open.unwrap_or_else(|| format!("{prefix}{}", last.id)),
            agent: &agent,
            title: &format!(
                "{} came in for “{}” while the app was closed",
                evs.len(),
                t.name
            ),
            sub: &sub,
            yes: (
                "Run them",
                "effects.lateTrigger",
                json!({ "trigger": t.id, "upTo": last.id, "run": true }),
                "Running them now",
            ),
            other: (
                "Leave them",
                "effects.lateTrigger",
                json!({ "trigger": t.id, "upTo": last.id, "run": false }),
                "Left alone",
            ),
        },
    )
    .await?;
    Ok(())
}
/// The person's answer to that card: run every event it listed, or leave them. Returns how many.
pub async fn answer_late(db: &PgPool, c: &str, id: &str, up_to: &str, run: bool) -> R<i32> {
    let up_to = up_to.parse::<i64>().unwrap_or(0);
    if !run {
        return Ok(sqlx::query("update trigger_runs set state = 'skipped' where company_id = $1::uuid and trigger_id = $2 and state = 'asked' and event_id <= $3")
            .bind(c)
            .bind(id)
            .bind(up_to)
            .execute(db)
            .await?
            .rows_affected() as i32);
    }
    let Some(t) = trigger_of(db, c, id).await? else {
        return Err(Error::Other("That trigger is gone".into()));
    };
    let n: i64 = sqlx::query_scalar("select count(*) from trigger_runs where company_id = $1::uuid and trigger_id = $2 and state = 'asked' and event_id <= $3")
        .bind(c)
        .bind(id)
        .bind(up_to)
        .fetch_one(db)
        .await?;
    let names = stage_names(db, c).await?;
    start_kept(db, c, &t, "asked", n, &names).await
}
/// Every minute: companies whose triggers have events over yesterday's cap and room today get a match job.
pub async fn tick_waiting(db: &PgPool) -> R<usize> {
    let cs: Vec<String> = sqlx::query_scalar("select distinct t.company_id::text from agent_triggers t where t.enabled
          and exists (select 1 from trigger_runs r where r.company_id = t.company_id and r.trigger_id = t.id and r.state = 'waiting')
          and (select count(*) from trigger_runs r where r.company_id = t.company_id and r.trigger_id = t.id and r.state = 'started' and r.at > now() - interval '1 day') < t.daily_cap")
        .fetch_all(db)
        .await?;
    for c in &cs {
        sqlx::query("select pipeline.queue_trigger_match($1::uuid)")
            .bind(c)
            .execute(db)
            .await?;
    }
    Ok(cs.len())
}
/// The job `triggers.match`: pair each new event with the switched-on triggers it passes, once per pair, under each
/// trigger's daily cap, and queue the work (a playbook's run or an agent's ask) paying from the trigger's budget. An
/// event is compared with when the trigger was switched on, however long ago it came in: over the cap it waits for the
/// next day; after the app was closed for more than a day it asks first.
pub async fn match_events(db: &PgPool, c: &str) -> R<Matched> {
    sqlx::query(
        "delete from trigger_events e where company_id = $1::uuid and at < now() - interval '30 days' and processed_at is not null
           and not exists (select 1 from trigger_runs r where r.event_id = e.id and r.state in ('waiting', 'asked'))",
    )
    .bind(c)
    .execute(db)
    .await?;
    let rows = sqlx::query("select id::text as id, kind, source, ref, data, at from trigger_events where company_id = $1::uuid and processed_at is null order by at, id")
        .bind(c)
        .fetch_all(db)
        .await?;
    let evs: Vec<Event> = rows.iter().map(event_of).collect();
    let ts: Vec<Trigger> = triggers_of(db, c)
        .await?
        .into_iter()
        .filter(|t| t.enabled)
        .collect();
    let names = stage_names(db, c).await?;
    let (mut started, mut waits, mut asks) = (0, 0, 0);
    // Yesterday's overflow goes first, as far as today's cap allows.
    for t in &ts {
        let room = t.daily_cap - started_today(db, c, &t.id).await?;
        if room > 0 {
            started += start_kept(db, c, t, "waiting", i64::from(room), &names).await?;
        }
    }
    if (evs.is_empty() || ts.is_empty()) && started == 0 {
        mark_seen(db, &evs).await?;
        return Ok(Matched {
            note: "Triggers: nothing new".into(),
        });
    }
    let mut late: Vec<&Trigger> = vec![];
    for e in &evs {
        let is_test = js::truthy(at(&e.data, "test")); // "Send a test" is for Test with the last event only
        let is_late = Utc::now() - e.at > chrono::Duration::hours(LATE_HOURS);
        let eat = js_ms(e.at);
        for t in ts.iter().filter(|t| {
            !is_test && t.enabled_at.map_or(!is_late, |x| eat >= js_ms(x)) && e.passes(t, &names)
        }) {
            let line = e.line(&names);
            let (state, note) = if is_late {
                ("asked", format!("Came in while the app was closed: {line}"))
            } else if started_today(db, c, &t.id).await? >= t.daily_cap {
                (
                    "waiting",
                    format!(
                        "Daily cap of {} reached, so it waits for tomorrow: {line}",
                        t.daily_cap
                    ),
                )
            } else {
                ("started", line)
            };
            let claim: Option<i32> = sqlx::query_scalar("insert into trigger_runs (company_id, trigger_id, event_id, state, note) values ($1::uuid,$2,$3::bigint,$4,$5) on conflict do nothing returning 1")
                .bind(c)
                .bind(&t.id)
                .bind(e.id.parse::<i64>().unwrap_or(0))
                .bind(state)
                .bind(&note)
                .fetch_optional(db)
                .await?;
            if claim.is_none() {
                continue; // this pair ran already
            }
            match state {
                "asked" => {
                    asks += 1;
                    if !late.iter().any(|x| x.id == t.id) {
                        late.push(t);
                    }
                }
                "waiting" => waits += 1,
                _ => {
                    if let Err(err) = start_run(db, c, t, e, &names).await {
                        put_back(db, c, t, e, None).await?;
                        return Err(err);
                    }
                    started += 1;
                }
            }
        }
        // Seen only once its work is queued or kept: a stop halfway picks up where it was.
        mark_seen(db, std::slice::from_ref(e)).await?;
    }
    for t in late {
        ask_late(db, c, t, &names).await?;
    }
    let mut also = String::new();
    if waits > 0 {
        also += &format!(", {waits} over the daily cap wait for tomorrow");
    }
    if asks > 0 {
        also += &format!(", {asks} from while the app was closed wait for a yes");
    }
    Ok(Matched {
        note: format!(
            "Triggers: {started} started{also} from {} {}",
            evs.len(),
            if evs.len() == 1 { "event" } else { "events" }
        ),
    })
}
async fn mark_seen(db: &PgPool, evs: &[Event]) -> R<()> {
    let ids: Vec<i64> = evs.iter().filter_map(|e| e.id.parse().ok()).collect();
    if !ids.is_empty() {
        sqlx::query("update trigger_events set processed_at = now() where id = any($1)")
            .bind(ids)
            .execute(db)
            .await?;
    }
    Ok(())
}

// ---- webhooks and forms ------------------------------------------------------------------------------------------------

/// `sha256(s)` as hex.
fn sha(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}
/// The app's `appUrl()`: APP_URL, else NEXT_PUBLIC_APP_URL, else this computer (one trailing slash off).
fn app_url() -> String {
    let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let u = get("APP_URL")
        .or_else(|| get("NEXT_PUBLIC_APP_URL"))
        .unwrap_or_else(|| {
            format!(
                "http://localhost:{}",
                get("PORT").unwrap_or_else(|| "3000".into())
            )
        });
    u.strip_suffix('/').map(str::to_owned).unwrap_or(u)
}
/// The app's `publicUrl()`: the address the outside world uses (PUBLIC_URL when it's a plain origin, else appUrl()).
pub fn public_url() -> String {
    static ORIGIN: LazyLock<Regex> = LazyLock::new(|| {
        RegexBuilder::new(&format!(r"^https?://[^/{}]+$", js::WS))
            .case_insensitive(true)
            .build()
            .expect("re")
    });
    let p = std::env::var("PUBLIC_URL").unwrap_or_default();
    let p = js::trim(&p).trim_end_matches('/').to_owned();
    if ORIGIN.is_match(&p) { p } else { app_url() }
}
/// What a trigger's sealed hook token is tied to (its row).
pub fn hook_ctx(company: &str, id: &str) -> String {
    format!("agent_triggers|{}|{id}", company.to_ascii_lowercase())
}

/// The trigger's address: made on first ask (or anew), shown again from its sealed copy.
pub async fn hook_url(db: &PgPool, company: &str, id: &str, fresh: bool) -> R<String> {
    use crate::abm_linkedin::util::{abm_key_from_env, rand_bytes, seal, unseal};
    use base64::Engine;
    let row: Option<Option<String>> = sqlx::query_scalar(
        "select hook_sealed from agent_triggers where company_id = $1::uuid and id = $2",
    )
    .bind(company)
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some(sealed) = row else {
        return Err(Error::Other("That trigger is gone".into()));
    };
    let key = abm_key_from_env();
    let mut token = if fresh {
        None
    } else {
        unseal(&key, &hook_ctx(company, id), sealed.as_deref())
            .filter(js::truthy)
            .map(|v| js::string(&v))
    };
    if token.is_none() {
        let t = format!(
            "th_{}",
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(rand_bytes::<24>())
        );
        let sealed = seal(&key, &hook_ctx(company, id), &json!(t))
            .map_err(|_| Error::Other("Couldn't seal".into()))?;
        sqlx::query("update agent_triggers set hook_hash = $3, hook_sealed = $4, updated_at = now() where company_id = $1::uuid and id = $2")
            .bind(company)
            .bind(id)
            .bind(sha(&t))
            .bind(sealed)
            .execute(db)
            .await?;
        token = Some(t);
    }
    Ok(format!(
        "{}/api/hooks/{}",
        public_url(),
        token.unwrap_or_default()
    ))
}

static FREE: LazyLock<Regex> = LazyLock::new(|| {
    RegexBuilder::new(r"^(gmail|googlemail|yahoo|hotmail|outlook|live|icloud|me|aol|proton|protonmail|gmx|mail|yandex|zoho)\.")
        .case_insensitive(true)
        .build()
        .expect("re")
});

/// Any JSON or form body → flat fields ("answers.0.email": "…"), each as it was sent (the address takes 64 KB at most),
/// in JavaScript's key order.
pub fn flatten(v: &Value) -> Map<String, Value> {
    fn go(v: &Value, pre: &str, out: &mut Map<String, Value>) {
        if v.is_null() {
            return;
        }
        let key = |k: &str| {
            if pre.is_empty() {
                k.to_owned()
            } else {
                format!("{pre}.{k}")
            }
        };
        match v {
            Value::Object(m) => {
                for (k, x) in js_entries(m) {
                    go(x, &key(k), out);
                }
            }
            Value::Array(a) => {
                for (i, x) in a.iter().enumerate() {
                    go(x, &key(&i.to_string()), out);
                }
            }
            _ => {
                if !pre.is_empty() {
                    out.insert(pre.to_owned(), json!(js::string(v)));
                }
            }
        }
    }
    let mut out = Map::new();
    go(v, "", &mut out);
    js_ordered(out)
}

static EMAIL_KEY: LazyLock<Regex> =
    LazyLock::new(|| ci(r"^(e-?mail|email_?address|work_?email|sl_lead_email|lead_?email)$"));
static EMAIL_VAL: LazyLock<Regex> =
    LazyLock::new(|| ci(&format!(r"^[^{ws}@]+@[^{ws}@]+\.[a-z]{{2,}}$", ws = js::WS)));
static FIRST: LazyLock<Regex> = LazyLock::new(|| ci(r"^first_?name$"));
static LAST: LazyLock<Regex> = LazyLock::new(|| ci(r"^last_?name$"));
static NAME: LazyLock<Regex> = LazyLock::new(|| ci(r"^(name|full_?name|your_?name)$"));
static SITE: LazyLock<Regex> =
    LazyLock::new(|| ci(r"^(website|domain|company_?(website|domain|url)|url)$"));
static COMPANY: LazyLock<Regex> =
    LazyLock::new(|| ci(r"^(company|company_?name|organi[sz]ation|business)$"));
static TITLE: LazyLock<Regex> = LazyLock::new(|| ci(r"^(title|job_?title|role|position)$"));
fn ci(p: &str) -> Regex {
    RegexBuilder::new(p)
        .case_insensitive(true)
        .build()
        .expect("re")
}

/// The person and company in a form, whatever the form tool calls its fields.
pub fn subject_of(fields: &Map<String, Value>) -> Value {
    let text = |v: &Value| js::string(v);
    let by = |re: &Regex| -> Option<String> {
        fields
            .iter()
            .find(|(k, v)| {
                re.is_match(k.rsplit('.').next().unwrap_or(k)) && !js::trim(&text(v)).is_empty()
            })
            .map(|(_, v)| js::trim(&text(v)).to_owned())
    };
    let email = by(&EMAIL_KEY)
        .or_else(|| {
            fields
                .values()
                .map(text)
                .find(|v| EMAIL_VAL.is_match(js::trim(v)))
        })
        .map(|e| js::trim(&e).to_lowercase());
    let (first, last) = (by(&FIRST), by(&LAST));
    let name = by(&NAME).or_else(|| {
        let n = [first, last]
            .into_iter()
            .flatten()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        (!n.is_empty()).then_some(n)
    });
    let site = by(&SITE);
    let mut domain: Option<String> = site.and_then(|s| {
        let u = if s.starts_with("http:") || s.starts_with("https:") {
            s
        } else {
            format!("https://{s}")
        };
        url::Url::parse(&u).ok().map(|x| {
            let h = x.host_str().unwrap_or("").to_lowercase();
            h.strip_prefix("www.").map(str::to_owned).unwrap_or(h)
        })
    });
    if domain.is_none()
        && let Some(e) = &email
    {
        let host = e.split('@').nth(1);
        if !FREE.is_match(host.unwrap_or("")) {
            domain = host.map(str::to_owned);
        }
    }
    let company = by(&COMPANY);
    let title = by(&TITLE);
    let mut m = Map::new();
    if let Some(e) = email.filter(|e| !e.is_empty()) {
        m.insert("email".into(), json!(e));
    }
    if let Some(n) = name.filter(|n| !n.is_empty()) {
        m.insert("name".into(), json!(js::slice(&n, 120)));
    }
    if let Some(t) = title.filter(|n| !n.is_empty()) {
        m.insert("title".into(), json!(js::slice(&t, 120)));
    }
    if let Some(c) = company.filter(|n| !n.is_empty()) {
        m.insert("company".into(), json!(js::slice(&c, 120)));
    }
    if let Some(d) = domain.filter(|n| !n.is_empty()) {
        m.insert("domain".into(), json!(d));
    }
    Value::Object(m)
}

/// A reply's text, cleaned: tags, the quoted thread and "On … wrote:" off, one line. All of it: a "don't contact us
/// again" can come last.
pub fn clean_text(t: &str) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").expect("re"));
    static QUOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\n>.*$").expect("re"));
    static WROTE: LazyLock<Regex> =
        LazyLock::new(|| ci(r"On [^\n\r\u{2028}\u{2029}]{5,80} wrote:(?s:.)*$"));
    static WS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(&format!("[{}]+", js::WS)).expect("re"));
    let t = TAG.replace_all(t, " ");
    let t = QUOTE.replace(&t, "");
    let t = WROTE.replace(&t, "");
    let t = WS.replace_all(&t, " ");
    js::trim(&t).to_owned()
}

/// What a hook answers: the event's line, or a refusal (status and words).
pub enum Hooked {
    Ok(String),
    No(u16, String),
}

/// A form or webhook arrived: one event for its trigger (kept even while it's off, for Test with the last event).
pub async fn receive_hook(db: &PgPool, token: &str, body: &Value, test: bool) -> R<Hooked> {
    let t = sqlx::query(
        "select company_id::text as company_id, id, event from agent_triggers where hook_hash = $1",
    )
    .bind(sha(token))
    .fetch_optional(db)
    .await?;
    let Some(t) = t else {
        return Ok(Hooked::No(
            404,
            "Unknown address: copy it again from the playbook".into(),
        ));
    };
    let (company, id, event): (String, String, String) =
        (t.get("company_id"), t.get("id"), t.get("event"));
    let today: i32 = sqlx::query_scalar("select count(*)::int as n from trigger_events where company_id = $1::uuid and kind in ('webhook', 'reply') and data->>'trigger' = $2 and at > now() - interval '1 day'")
        .bind(&company)
        .bind(&id)
        .fetch_one(db)
        .await?;
    if today >= 1000 {
        return Ok(Hooked::No(429, "Over 1,000 today for this address".into()));
    }
    let fields = flatten(body);
    if fields.is_empty() {
        return Ok(Hooked::No(
            400,
            "Send the form's fields as JSON or a form post".into(),
        ));
    }
    let subject = subject_of(&fields);
    let now = chrono::Utc::now().timestamp_millis();
    if event == "reply" {
        let Some((intent, text, app)) = hook_reply(db, &company, &fields, test).await? else {
            return Ok(Hooked::No(
                400,
                "No reply text in it: send the reply's message".into(),
            ));
        };
        let mut data = Map::new();
        data.insert("trigger".into(), json!(id));
        data.insert("subject".into(), subject);
        data.insert("intent".into(), json!(intent));
        data.insert("text".into(), json!(text));
        data.insert("app".into(), json!(app));
        if test {
            data.insert("test".into(), json!(true));
        }
        let data = Value::Object(data);
        sqlx::query("insert into trigger_events (company_id, kind, source, ref, data) values ($1::uuid, 'reply', $2, $3, $4::jsonb)")
            .bind(&company)
            .bind(&app)
            .bind(format!("{id}:{now}"))
            .bind(stringify(&data))
            .execute(db)
            .await?;
        if !test {
            queue_if_on(db, &company).await?;
        }
        return Ok(Hooked::Ok(event_line("reply", &app, &data, &Map::new())));
    }
    let mut data = Map::new();
    data.insert("trigger".into(), json!(id));
    data.insert("fields".into(), Value::Object(fields));
    data.insert("subject".into(), subject);
    if test {
        data.insert("test".into(), json!(true));
    }
    let data = Value::Object(data);
    sqlx::query("insert into trigger_events (company_id, kind, source, ref, data) values ($1::uuid, 'webhook', 'webhook', $2, $3::jsonb)")
        .bind(&company)
        .bind(format!("{id}:{now}"))
        .bind(stringify(&data))
        .execute(db)
        .await?;
    if !test {
        queue_if_on(db, &company).await?;
    }
    Ok(Hooked::Ok(event_line(
        "webhook",
        "webhook",
        &data,
        &Map::new(),
    )))
}

/// A reply posted by Smartlead or HeyReach (or any tool): its kind, text and tool (the inbox's sorting; plain rules
/// for a test, so a test never costs).
async fn hook_reply(
    db: &PgPool,
    company: &str,
    fields: &Map<String, Value>,
    test: bool,
) -> R<Option<(String, String, String)>> {
    static REPLY_KEY: LazyLock<Regex> =
        LazyLock::new(|| ci(r"reply.*(text|body|message)|(^|\.)reply_?(text|body|message)?$"));
    static TEXT_KEY: LazyLock<Regex> =
        LazyLock::new(|| ci(r"(^|\.)(message|text|body|content|plain_?text|html)$"));
    static HEYREACH: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"linkedin\.com|heyreach|profile_?url").expect("re"));
    static SMARTLEAD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"sl_|smartlead|email_reply").expect("re"));
    let all = stringify(&Value::Object(fields.clone())).to_lowercase();
    let pick = |re: &Regex| {
        fields
            .iter()
            .find(|(k, v)| re.is_match(k) && !js::trim(&js::string(v)).is_empty())
            .map(|(_, v)| js::string(v))
    };
    let text = pick(&REPLY_KEY)
        .or_else(|| pick(&TEXT_KEY))
        .map(|t| clean_text(&t))
        .unwrap_or_default();
    if text.is_empty() {
        return Ok(None);
    }
    let app = if HEYREACH.is_match(&all) {
        "heyreach"
    } else if SMARTLEAD.is_match(&all) {
        "smartlead"
    } else {
        "webhook"
    };
    let intent = if test {
        crate::outbound::replies::rule_intent(&text, false)
            .0
            .to_owned()
    } else {
        crate::outbound::replies::classify_reply(db, company, &text, false)
            .await
            .map_err(|e| Error::Other(e.to_string()))?
            .0
    };
    Ok(Some((intent, text, app.to_owned())))
}

/// A reply the reply inbox has just sorted (Instantly today, or the Outbound agent's own): one event. Kept even while
/// no trigger is on, for Test with the last event.
pub struct ReplyIn<'a> {
    pub app: &'a str,
    pub r#ref: &'a str,
    pub email: &'a str,
    pub name: Option<&'a str>,
    pub title: Option<&'a str>,
    pub company: Option<&'a str>,
    pub intent: &'a str,
    pub text: Option<&'a str>,
}
pub async fn reply_event(db: &PgPool, company: &str, r: &ReplyIn<'_>) -> R<()> {
    let email = js::trim(r.email).to_lowercase();
    let host = email.split('@').nth(1).unwrap_or("").to_owned();
    let mut subject = Map::new();
    subject.insert("email".into(), json!(email));
    for (k, v) in [("name", r.name), ("title", r.title), ("company", r.company)] {
        if let Some(v) = v.filter(|v| !v.is_empty()) {
            subject.insert(k.into(), json!(v));
        }
    }
    if !host.is_empty() && !FREE.is_match(&host) {
        subject.insert("domain".into(), json!(host));
    }
    let data = json!({
        "subject": subject,
        "intent": if reply_kind(r.intent).is_some() { r.intent } else { "other" },
        "text": clean_text(r.text.unwrap_or("")),
        "app": r.app,
    });
    sqlx::query("insert into trigger_events (company_id, kind, source, ref, data) values ($1::uuid, 'reply', $2, $3, $4::jsonb)")
        .bind(company)
        .bind(r.app)
        .bind(r.r#ref)
        .bind(stringify(&data))
        .execute(db)
        .await?;
    queue_if_on(db, company).await
}

// ---- the rows the screens show -----------------------------------------------------------------------------------------

/// A trigger with its page's last look and its last run's note (the app's `TriggerRow`).
#[derive(Debug, Clone)]
pub struct TriggerRow {
    pub id: String,
    pub name: String,
    pub then: Value,
    pub pid: Option<String>,
    pub event: String,
    pub filters: Value,
    pub daily_cap: i32,
    pub budget_id: Option<String>,
    pub enabled: bool,
    pub last: Option<String>,
    pub checked_at: Option<DateTime<Utc>>,
    pub changed_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
}
/// A company's triggers (all, or the ones that run these playbooks) with their page's last look and last run.
pub async fn trigger_rows(
    db: &PgPool,
    company: &str,
    playbooks: Option<&[String]>,
) -> R<Vec<TriggerRow>> {
    let sql = format!(
        "select t.id, t.name, t.then_do, t.then_do->>'id' as pid, t.event, t.filters, t.daily_cap, t.budget_id, t.enabled, t.created_at,
            (select note from trigger_runs r where r.company_id = t.company_id and r.trigger_id = t.id order by at desc limit 1) as last,
            w.checked_at, w.changed_at, w.error
       from agent_triggers t left join page_watches w on w.company_id = t.company_id and w.trigger_id = t.id
      where t.company_id = $1::uuid {} order by t.created_at",
        if playbooks.is_some() {
            "and t.then_do->>'kind' = 'playbook' and t.then_do->>'id' = any($2)"
        } else {
            ""
        }
    );
    let mut q = sqlx::query(&sql).bind(company);
    if let Some(p) = playbooks {
        q = q.bind(p.to_vec());
    }
    Ok(q.fetch_all(db)
        .await?
        .iter()
        .map(|r| TriggerRow {
            id: r.get("id"),
            name: r.get("name"),
            then: r.get("then_do"),
            pid: r.get("pid"),
            event: r.get("event"),
            filters: r.get("filters"),
            daily_cap: r.get("daily_cap"),
            budget_id: r.get("budget_id"),
            enabled: r.get("enabled"),
            last: r.get("last"),
            checked_at: r.get("checked_at"),
            changed_at: r.get("changed_at"),
            error: r.get("error"),
        })
        .collect())
}
/// A trigger as the screens show it: the event, its filters, the address (webhooks, replies) or page, limits, last.
pub fn when_of(t: &TriggerRow, hook: Option<&str>) -> Value {
    let f = &t.filters;
    let mut m = Map::new();
    m.insert("event".into(), json!(t.event));
    if let Some(s) = at(f, "stages").as_array().filter(|a| !a.is_empty()) {
        m.insert("stages".into(), Value::Array(s.clone()));
    }
    if js::truthy(at(f, "minAmount")) {
        m.insert("minAmount".into(), at(f, "minAmount").clone());
    }
    let page = t.event == "page.changed";
    if let Some(h) = hook.filter(|h| !h.is_empty()) {
        m.insert("url".into(), json!(h));
    } else if page && js::truthy(at(f, "url")) {
        m.insert("url".into(), at(f, "url").clone());
    }
    if page {
        if js::truthy(at(f, "paid")) {
            m.insert("paid".into(), json!(true));
        }
        let mut p = Map::new();
        if let Some(c) = t.checked_at {
            p.insert("checkedAt".into(), json!(iso(c)));
        }
        if let Some(c) = t.changed_at {
            p.insert("changedAt".into(), json!(iso(c)));
        }
        if let Some(e) = t.error.as_ref().filter(|e| !e.is_empty()) {
            p.insert("error".into(), json!(e));
        }
        m.insert("page".into(), Value::Object(p));
    }
    if js::truthy(at(f, "contains")) {
        m.insert("contains".into(), at(f, "contains").clone());
        if js::truthy(at(f, "field")) {
            m.insert("field".into(), at(f, "field").clone());
        }
    }
    if let Some(i) = at(f, "intents").as_array().filter(|a| !a.is_empty()) {
        m.insert("intents".into(), Value::Array(i.clone()));
    }
    m.insert("dailyCap".into(), json!(t.daily_cap));
    m.insert("budgetId".into(), json!(t.budget_id));
    m.insert("enabled".into(), json!(t.enabled));
    if let Some(l) = t.last.as_ref().filter(|l| !l.is_empty()) {
        m.insert("last".into(), json!(l));
    }
    Value::Object(m)
}

pub(super) fn crm_name(source: &str) -> &'static str {
    match source {
        "hubspot" => "HubSpot",
        "salesforce" => "Salesforce",
        _ => "Zoho CRM",
    }
}

/// The CRM names and budgets a trigger's form offers (both views share them).
async fn crm_choices(db: &PgPool, company: &str) -> (Vec<Value>, Vec<Value>) {
    let budgets = super::schedules::named_choices(db, company)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|(id, name, _)| json!({ "id": id, "name": name }))
        .collect();
    let crm: Vec<String> = sqlx::query_scalar("select distinct source from wh.sources where company_id = $1::uuid and source in ('hubspot', 'zoho_crm', 'salesforce') and enabled")
        .bind(company)
        .fetch_all(db)
        .await
        .unwrap_or_default();
    (crm.iter().map(|c| json!(crm_name(c))).collect(), budgets)
}
/// `[...new Set(Object.values(names))].slice(0, 60)`.
fn stage_list(names: &Map<String, Value>) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for v in names.values() {
        if !out
            .iter()
            .any(|x| js::strict_eq(x, v) || (x.is_null() && v.is_null()))
        {
            out.push(v.clone());
        }
    }
    out.truncate(60);
    out
}

/// GET chief.triggers (Schedules & triggers): every trigger, an agent's or a playbook's, with its "When" and its last
/// run.
pub async fn view(db: &PgPool, company: &str, q: &ViewQuery) -> R<Value> {
    let v = sqlx::query("select (select max(updated_at) from agent_triggers where company_id = $1::uuid) t, (select max(at) from trigger_runs where company_id = $1::uuid) r,
      (select max(checked_at) from page_watches where company_id = $1::uuid) w, (select max(updated_at) from playbooks where company_id = $1::uuid) p, (select count(*)::int from agent_triggers where company_id = $1::uuid) n")
        .bind(company)
        .fetch_one(db)
        .await?;
    let ms = |k: &str| v.get::<Option<DateTime<Utc>>, _>(k).map_or(0, js_ms);
    let version = ms("t").max(ms("r")).max(ms("w")).max(ms("p")) + i64::from(v.get::<i32, _>("n"));
    if q.since == Some(version) {
        return Ok(same(version));
    }
    let rows = trigger_rows(db, company, None).await?;
    let pbs = sqlx::query("select id, name, state from playbooks where company_id = $1::uuid")
        .bind(company)
        .fetch_all(db)
        .await?;
    let mut list: Vec<Value> = vec![];
    let mut on = 0;
    for t in &rows {
        let hook = if t.event == "webhook" || t.event == "reply" {
            Some(hook_url(db, company, &t.id, false).await?)
        } else {
            None
        };
        let when = when_of(t, hook.as_deref());
        if at(&t.then, "kind").as_str() == Some("playbook") {
            let pid = js::string(at(&t.then, "id"));
            if let Some(pb) = pbs.iter().find(|p| p.get::<String, _>("id") == pid) {
                let name: String = pb.get("name");
                on += usize::from(t.enabled);
                list.push(json!({ "id": t.id, "name": name, "kind": "playbook", "playbook": { "id": pid, "name": name, "state": pb.get::<String, _>("state") }, "when": when }));
            }
        } else {
            on += usize::from(t.enabled);
            list.push(json!({ "id": t.id, "name": t.name, "kind": "ask", "agent": at(&t.then, "agent"), "say": at(&t.then, "say"), "when": when }));
        }
    }
    let names = stage_names(db, company).await?;
    let (crm, budgets) = crm_choices(db, company).await;
    let summary = json!({ "total": list.len(), "on": on, "crm": crm, "stages": stage_list(&names), "budgets": budgets });
    Ok(
        json!({ "version": version, "summary": summary, "rows": list, "nextCursor": null, "updatedAt": now_iso() }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Map<String, Value> {
        merge_names(
            &json!({ "p1": { "appt": "Demo booked", "2": "Two", "10": "Ten" }, "p0": { "closed": "Closed" } }),
        )
    }
    #[test]
    fn stage_names_in_javascript_order() {
        let n = names();
        let keys: Vec<&String> = n.keys().collect();
        assert_eq!(keys, vec!["2", "10", "appt", "closed"]);
    }
    #[test]
    fn deal_lines() {
        let n = names();
        let d = json!({ "name": "Acme", "stage": "appt", "from": "closed", "amount": 24000.4, "currency": "USD" });
        assert_eq!(
            event_line("crm.deal.stage", "hubspot", &d, &n),
            "Acme moved to Demo booked from Closed ($24,000, HubSpot)"
        );
        let d = json!({ "name": null, "stage": "x", "amount": 1234567, "currency": "EUR" });
        assert_eq!(
            event_line("crm.deal.created", "zoho", &d, &n),
            "New deal: A deal in x (EUR 1,234,567, Zoho CRM)"
        );
        assert_eq!(
            event_line("crm.deal.won", "other", &json!({}), &n),
            "A deal was won (other)"
        );
    }
    #[test]
    fn form_reply_and_page_lines() {
        let n = Map::new();
        let d = json!({ "fields": { "a": "1", "b": "2" }, "subject": {}, "test": true });
        assert_eq!(
            event_line("webhook", "webhook", &d, &n),
            "Test: Webhook with 2 fields"
        );
        let d = json!({ "subject": { "email": "a@b.co", "domain": "b.co" }, "intent": "meeting", "app": "heyreach" });
        assert_eq!(
            event_line("reply", "heyreach", &d, &n),
            "Wants a meeting: a@b.co, b.co replied (HeyReach)"
        );
        let d = json!({ "url": "https://www.acme.com/pricing/", "added": [], "removed": ["Old price"], "counts": { "added": 2, "removed": 1 } });
        assert_eq!(
            event_line("page.changed", "page", &d, &n),
            "acme.com/pricing changed: “Old price” removed (+2 more)"
        );
        assert_eq!(
            event_line("page.changed", "page", &json!({}), &n),
            "A page changed"
        );
    }
    #[test]
    fn filters() {
        let n = names();
        let f = json!({ "stages": ["demo booked"], "minAmount": 1000 });
        let d = json!({ "stage": "appt", "amount": 5000 });
        assert!(passes(
            "t",
            "crm.deal.stage",
            &f,
            "crm.deal.stage",
            "hubspot",
            &d,
            &n
        ));
        let d = json!({ "stage": "appt", "amount": 500 });
        assert!(!passes(
            "t",
            "crm.deal.stage",
            &f,
            "crm.deal.stage",
            "hubspot",
            &d,
            &n
        ));
        let f = json!({ "contains": "VP", "field": "title" });
        let d = json!({ "trigger": "t", "fields": { "lead.Title": "vp sales" } });
        assert!(passes("t", "webhook", &f, "webhook", "webhook", &d, &n));
        assert!(!passes("u", "webhook", &f, "webhook", "webhook", &d, &n));
        let f = json!({ "intents": ["meeting"] });
        assert!(passes(
            "t",
            "reply",
            &f,
            "reply",
            "x",
            &json!({ "intent": "meeting" }),
            &n
        ));
        assert!(!passes("t", "reply", &f, "reply", "x", &json!({}), &n));
    }
    #[test]
    fn flattens_and_finds_the_person() {
        let f = flatten(
            &json!({ "lead": { "first_name": "Jane", "last_name": "Cho", "email_address": "Jane@Northwind.example", "company_name": "Northwind" }, "2": 5, "1": true, "message": "Hi" }),
        );
        let keys: Vec<&String> = f.keys().collect();
        assert_eq!(keys[0], "1");
        assert_eq!(keys[1], "2");
        let s = subject_of(&f);
        assert_eq!(
            s,
            json!({ "email": "jane@northwind.example", "name": "Jane Cho", "company": "Northwind", "domain": "northwind.example" })
        );
        let s = subject_of(&flatten(
            &json!({ "email": "x@gmail.com", "website": "WWW.Acme.io/x" }),
        ));
        assert_eq!(s, json!({ "email": "x@gmail.com", "domain": "acme.io" }));
    }
    #[test]
    fn keeps_whole_forms_and_replies() {
        let long = format!(
            "{}Please don't contact us again.",
            "We looked. ".repeat(300)
        );
        assert_eq!(clean_text(&long), long);
        let mut m = Map::new();
        for i in 0..90 {
            m.insert(format!("q{i:02}"), json!("x"));
        }
        m.insert("message".into(), json!(long));
        let f = flatten(&Value::Object(m));
        assert_eq!(f.len(), 91);
        // A filter on the last field, on words past its first 500 characters.
        let d = json!({ "trigger": "t", "fields": f });
        let w = json!({ "contains": "contact us again", "field": "message" });
        assert!(passes(
            "t",
            "webhook",
            &w,
            "webhook",
            "webhook",
            &d,
            &Map::new()
        ));
        assert_eq!(
            crate::outbound::replies::rule_intent(&long, false).0,
            "opt_out"
        );
        assert_eq!(
            crate::outbound::replies::rule_intent("Please don't contact me until March", false).0,
            "not_now"
        );
    }
    #[test]
    fn cleans_reply_text() {
        assert_eq!(
            clean_text("<p>Yes  please</p>\nOn Mon, Dec 1 2026 Bob wrote:\n> old"),
            "Yes please"
        );
    }
    #[test]
    fn page_addresses() {
        let ok = |s: &str| page_url_or_throw(&json!(s)).ok();
        assert_eq!(
            ok("Example.com/a#x").as_deref(),
            Some("https://example.com/a")
        );
        assert_eq!(ok("").as_deref(), Some(""));
        assert!(ok("localhost").is_none());
        assert!(ok("1.2.3.4").is_none());
        assert!(ok("http://[::1]/").is_none());
    }
    #[test]
    fn ids_look_like_the_apps() {
        let id = new_id();
        assert!(
            Regex::new(r"^trg_[a-z0-9]{11}$").expect("re").is_match(&id),
            "{id}"
        );
    }
}
