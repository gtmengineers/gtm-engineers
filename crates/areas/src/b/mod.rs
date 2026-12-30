//! The chat-first app's data layer (its `pipeline/views`, `pipeline/actions`, `pipeline/b`): what `/api/v`, `/api/l`,
//! `/api/t`, `/api/a` and `/api/live` answer, for the signed-in person's company. Answers are the app's exactly,
//! versions included (its string hash over `JSON.stringify`).

pub mod ai;
pub mod areas;
pub mod budgets;
pub mod changes;
pub mod chat_index;
pub mod chat_store;
pub mod chief;
pub mod claude_usage;
pub mod coworker;
pub mod dashboard;
pub mod data_page;
pub mod facts;
pub mod find;
pub mod frame_company;
pub mod frame_session;
pub mod goal_plans;
pub mod goal_templates;
pub mod health;
pub mod jobs;
pub mod mail;
pub mod measure;
pub mod memory;
pub mod missed;
pub mod outbound_data;
pub mod page_watch;
pub mod pb;
pub mod playbook_abm;
pub mod playbook_data;
pub mod playbook_list;
pub mod playbook_triggers;
pub mod posts;
pub mod price_links;
pub mod profile;
pub mod records;
pub mod repeat;
pub mod runs;
pub mod schedules;
pub mod search;
pub mod search_act;
pub mod search_build;
pub mod search_track;
pub mod setup;
pub mod site_digest;
pub mod site_first;
pub mod site_pages;
pub mod site_rest;
pub mod suggest;
pub mod suggest_deliver;
pub mod suggest_learn;
pub mod suggest_loops;
pub mod suggest_more;
pub mod suggest_prefs;
pub mod suggest_rules;
pub mod triggers;
pub mod urls;
pub mod views;
pub mod work_shape;
pub mod write_in;

use serde_json::{Value, json};
use std::sync::LazyLock;

pub use gtm_auth::own::{CompanySession, Role};

/// What a view is asked: `since` (the version the screen has), the page cursor and the other query parameters, in
/// the order they came.
#[derive(Debug, Clone, Default)]
pub struct ViewQuery {
    pub since: Option<i64>,
    pub cursor: i64,
    pub params: Vec<(String, String)>,
    /// The language the screen asked in (`x-gtm-lang`, via `gtm_core::i18n::lang_from`): views with server-made text
    /// render it with `gtm_core::i18n::tr`/`render`. Empty = English.
    pub lang: &'static str,
}
impl ViewQuery {
    pub fn param(&self, k: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(x, _)| x == k)
            .map(|(_, v)| v.as_str())
    }
}

#[derive(Debug)]
pub enum Error {
    /// A refusal the screen shows (the app's 400 with a public message).
    Bad(String),
    Db(sqlx::Error),
    Other(String),
}
impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        Error::Db(e)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Bad(m) | Error::Other(m) => f.write_str(m),
            Error::Db(e) => write!(f, "{e}"),
        }
    }
}
pub type R<T> = Result<T, Error>;

/// The app's version hash: `[...s].reduce((h, ch) => (h * 31 + ch.charCodeAt(0)) >>> 0, 7)` (each code point's first
/// UTF-16 unit).
pub fn js_hash(s: &str) -> u32 {
    let mut h: u64 = 7;
    let mut buf = [0u16; 2];
    for c in s.chars() {
        let unit = c.encode_utf16(&mut buf)[0];
        h = (h * 31 + u64::from(unit)) & 0xffff_ffff;
    }
    h as u32
}
/// `js_hash(JSON.stringify(v))`.
pub fn hash_of(v: &Value) -> u32 {
    js_hash(&crate::wh::store::stringify(v))
}

/// `{ same: true, version }`: the screen already has this.
pub fn same(version: i64) -> Value {
    json!({ "same": true, "version": version })
}
/// A page: `{ version, summary, rows, nextCursor: null, updatedAt }`.
pub fn page(version: i64, summary: Value, rows: Vec<Value>, updated_at: &str) -> Value {
    json!({ "version": version, "summary": summary, "rows": rows, "nextCursor": null, "updatedAt": updated_at })
}

/// A database time as the app's driver reads it (node-pg: the fraction of a second as `1000 * parseFloat("0.<digits>")`,
/// cut to whole milliseconds), in milliseconds since 1970.
pub fn js_ms(t: chrono::DateTime<chrono::Utc>) -> i64 {
    let micros = t.timestamp_subsec_micros();
    let frac = format!("{micros:06}");
    let frac = frac.trim_end_matches('0');
    let ms = if frac.is_empty() {
        0.0
    } else {
        (1000.0 * format!("0.{frac}").parse::<f64>().unwrap_or(0.0)).trunc()
    };
    t.timestamp() * 1000 + ms as i64
}
/// A JavaScript time (milliseconds) as `toISOString` writes it.
pub fn iso_ms(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .unwrap_or_default()
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
/// A database time as `toISOString` writes it once the app's driver has read it.
pub fn iso(t: chrono::DateTime<chrono::Utc>) -> String {
    iso_ms(js_ms(t))
}
/// `new Date().toISOString()`.
pub fn now_iso() -> String {
    iso_ms(chrono::Utc::now().timestamp_millis())
}
/// `{ same: true, version }` when the screen already has `version`, else the answer.
pub fn same_or(since: Option<i64>, v: Value) -> Value {
    match v["version"].as_i64() {
        Some(ver) if since == Some(ver) => same(ver),
        _ => v,
    }
}
/// The app's `PAGE`: rows per page.
pub const PAGE: usize = 50;
pub const EPOCH: &str = "1970-01-01T00:00:00.000Z";

/// Each area's view, list and item-page ids (from the app's contracts list).
pub struct AreaIds {
    pub area: String,
    pub views: Vec<String>,
    pub lists: Vec<String>,
    pub things: Vec<String>,
}
pub static AREAS: LazyLock<Vec<AreaIds>> = LazyLock::new(|| {
    let v: Value = serde_json::from_str(include_str!("contracts.json")).expect("contracts.json");
    let strs = |x: &Value| -> Vec<String> {
        x.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|x| AreaIds {
                    area: x["area"].as_str().unwrap_or("").to_owned(),
                    views: strs(&x["views"]),
                    lists: strs(&x["lists"]),
                    things: strs(&x["things"]),
                })
                .collect()
        })
        .unwrap_or_default()
});

/// The keys a live signal names (the app's `keysOf` in `app/api/live`): views, one item page per id (or the kind),
/// lists, kinds, and every key of whole areas.
pub fn keys_of(c: &Value) -> Vec<Value> {
    let mut out = vec![];
    if let Some(v) = c["view"].as_str() {
        out.push(json!(["view", v]));
    }
    for v in c["views"].as_array().into_iter().flatten() {
        out.push(json!(["view", v]));
    }
    if let Some(t) = c["thing"].as_str() {
        match c["ids"].as_array() {
            Some(ids) => out.extend(ids.iter().map(|id| json!(["thing", t, id]))),
            None => out.push(json!(["thing", t])),
        }
    }
    for l in c["lists"].as_array().into_iter().flatten() {
        out.push(json!(["list", l]));
    }
    for k in c["things"].as_array().into_iter().flatten() {
        out.push(json!(["thing", k]));
    }
    for a in c["areas"].as_array().into_iter().flatten() {
        for x in AREAS.iter().filter(|x| Some(x.area.as_str()) == a.as_str()) {
            out.extend(x.views.iter().map(|v| json!(["view", v])));
            out.extend(x.lists.iter().map(|v| json!(["list", v])));
            out.extend(x.things.iter().map(|v| json!(["thing", v])));
        }
    }
    out
}

/// `a.localeCompare(b)` (ICU's root order, closely): letters compared without accents or case first (spaces, then
/// punctuation, then digits, then letters), then accents (none first), then case (lower first).
pub fn locale_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    fn class(c: char) -> u8 {
        if c.is_whitespace() {
            0
        } else if c.is_alphabetic() {
            3
        } else if c.is_numeric() {
            2
        } else {
            1
        }
    }
    /// Base letters, accents per letter, case per letter.
    type Keys = (Vec<(u8, String)>, Vec<Vec<char>>, Vec<bool>);
    fn keys(s: &str) -> Keys {
        let (mut base, mut marks, mut upper) = (vec![], vec![], vec![]);
        for c in s.nfd() {
            if is_combining_mark(c) {
                if let Some(m) = marks.last_mut() {
                    let m: &mut Vec<char> = m;
                    m.push(c);
                }
                continue;
            }
            base.push((class(c), c.to_lowercase().collect::<String>()));
            marks.push(vec![]);
            upper.push(c.is_uppercase());
        }
        (base, marks, upper)
    }
    let (ka, kb) = (keys(a), keys(b));
    ka.0.cmp(&kb.0)
        .then_with(|| ka.1.cmp(&kb.1))
        .then_with(|| ka.2.cmp(&kb.2))
}

#[cfg(test)]
mod tests {
    #[test]
    fn sorts_like_locale_compare() {
        // node: ["b","A","a","Á","B","z","viewer","Ówen Owner","Owen"].sort((x,y)=>x.localeCompare(y))
        let mut v = vec!["b", "A", "a", "Á", "B", "z", "viewer", "Ówen Owner", "Owen"];
        v.sort_by(|x, y| locale_cmp(x, y));
        assert_eq!(
            v,
            vec!["a", "A", "Á", "b", "B", "Owen", "Ówen Owner", "viewer", "z"]
        );
    }
    use super::*;
    #[test]
    fn hash_is_the_apps() {
        // node -e 'console.log([..."abc"].reduce((h,ch)=>(h*31+ch.charCodeAt(0))>>>0,7))'
        assert_eq!(js_hash("abc"), 304_891);
        assert_eq!(js_hash(""), 7);
        // h(JSON.stringify({a:"é😀x",b:[1,2.5,null]}))
        assert_eq!(
            hash_of(&json!({ "a": "é😀x", "b": [1, 2.5, null] })),
            2_395_861_825
        );
    }
    #[test]
    fn whole_area_keys() {
        let k = keys_of(&json!({ "company": "c", "areas": ["newsletter"], "version": 1 }));
        assert!(k.contains(&json!(["view", "newsletter.home"])), "{k:?}");
        let k = keys_of(
            &json!({ "thing": "search.competitor", "ids": ["a.com"], "view": "search.competitors" }),
        );
        assert_eq!(
            k,
            vec![
                json!(["view", "search.competitors"]),
                json!(["thing", "search.competitor", "a.com"])
            ]
        );
    }
}
