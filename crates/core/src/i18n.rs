//! The server's customer-facing text in the person's language: the same catalogs as the app (web/src/i18n/<code>.json,
//! built in here), English text as the key, `{name}` placeholders. The app sends the language in `x-gtm-lang`.
//!   tr(lang, "Hidden for today", &[])
//!   tr(lang, "Saved {name}", &[("name", &n)])
//!   trn(lang, n, "{count} card", "{count} cards", &[])
//! Missing → English. `xx` is the dev-only pseudo-language ([brackets], ~30% longer).
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

/// The languages, in the app's order (lib/i18n/index.ts `LANGS`).
pub const LANGS: &[&str] = &[
    "en", "de", "fr", "es", "it", "nl", "pt", "sv", "da", "no", "fi", "ja",
];

static FILES: &[(&str, &str)] = &[
    ("de", include_str!("../../../web/src/i18n/de.json")),
    ("fr", include_str!("../../../web/src/i18n/fr.json")),
    ("es", include_str!("../../../web/src/i18n/es.json")),
    ("it", include_str!("../../../web/src/i18n/it.json")),
    ("nl", include_str!("../../../web/src/i18n/nl.json")),
    ("pt", include_str!("../../../web/src/i18n/pt.json")),
    ("sv", include_str!("../../../web/src/i18n/sv.json")),
    ("da", include_str!("../../../web/src/i18n/da.json")),
    ("no", include_str!("../../../web/src/i18n/no.json")),
    ("fi", include_str!("../../../web/src/i18n/fi.json")),
    ("ja", include_str!("../../../web/src/i18n/ja.json")),
];

static CATALOGS: LazyLock<HashMap<&'static str, serde_json::Map<String, Value>>> =
    LazyLock::new(|| {
        FILES
            .iter()
            .map(|(l, s)| {
                (
                    *l,
                    serde_json::from_str::<Value>(s)
                        .ok()
                        .and_then(|v| v.as_object().cloned())
                        .unwrap_or_default(),
                )
            })
            .collect()
    });

/// A request's language from its `x-gtm-lang` header ("de", "de-DE", "nb" …); English when missing or unknown.
pub fn lang_from(header: Option<&str>) -> &'static str {
    let raw = header.unwrap_or("").trim().to_ascii_lowercase();
    let base = raw.split(['-', '_']).next().unwrap_or("");
    let base = if base == "nb" || base == "nn" {
        "no"
    } else {
        base
    };
    if base == "xx" {
        return "xx";
    }
    LANGS.iter().copied().find(|l| *l == base).unwrap_or("en")
}

fn fill(s: &str, vars: &[(&str, &str)]) -> String {
    let mut out = s.to_owned();
    for (k, v) in vars {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// The pseudo-language: accented, [bracketed], ~30% longer, placeholders kept.
pub fn pseudo(s: &str) -> String {
    let mut out = String::from("[");
    let mut in_ph = false;
    let mut letters = 0usize;
    for c in s.chars() {
        if c == '{' {
            in_ph = true;
        }
        if !in_ph {
            letters += 1;
        }
        out.push(if in_ph {
            c
        } else {
            match c {
                'a' => 'á',
                'e' => 'é',
                'i' => 'í',
                'o' => 'ö',
                'u' => 'ü',
                'A' => 'Å',
                'E' => 'É',
                'I' => 'Î',
                'O' => 'Ö',
                'U' => 'Ü',
                'c' => 'ç',
                'n' => 'ñ',
                x => x,
            }
        });
        if c == '}' {
            in_ph = false;
        }
    }
    out.push_str(&"·".repeat(letters.div_ceil(10) * 3));
    out.push(']');
    out
}

/// English text in `lang`, placeholders filled. Missing → English.
pub fn tr(lang: &str, english: &str, vars: &[(&str, &str)]) -> String {
    if lang == "xx" {
        return fill(&pseudo(english), vars);
    }
    let s = CATALOGS
        .get(lang)
        .and_then(|c| c.get(english))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(english);
    fill(s, vars)
}

/// The CLDR plural category for whole numbers (the app's Intl.PluralRules, for counts).
fn category(lang: &str, n: i64) -> &'static str {
    match lang {
        "ja" => "other",
        "fr" | "pt" if n == 0 || n == 1 => "one",
        _ if n == 1 => "one",
        _ => "other",
    }
}

/// A count with its plural form; `{count}` is filled for you. The key is the "one" text, as in the app's `tn`.
pub fn trn(lang: &str, count: i64, one: &str, other: &str, vars: &[(&str, &str)]) -> String {
    let n = count.to_string();
    let mut all = vec![("count", n.as_str())];
    all.extend_from_slice(vars);
    let english = if count == 1 { one } else { other };
    if lang == "xx" {
        return fill(&pseudo(english), &all);
    }
    let s = CATALOGS
        .get(lang)
        .and_then(|c| c.get(one))
        .and_then(Value::as_object)
        .and_then(|f| f.get(category(lang, count)).or_else(|| f.get("other")))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(english);
    fill(s, &all)
}

// ---- messages kept for later -------------------------------------------------------------------------------------
// Text made once (a suggestion card written by a watcher) and shown later in whoever's language looks: stored as JSON,
// rendered at read time with `render`. Shapes:
//   "Brightline"                                         as is (a name, a quote, a domain)
//   {"t": "Saved {name}", "v": {"name": …}}              tr; each var is itself a message
//   {"n": 3, "t": "{count} card", "o": "{count} cards"}  trn ("v" too)
//   {"j": [ … ], "s": ", "}                              the parts rendered and joined
//   {"d": [12, 21]}                                      a short date (month 1–12, day): "Dec 21", "21. Dez."
// Build them with `msg` / `msgn` (the extract script finds their English text, as it does tr/trn's).

/// A message to render later: `msg("Saved {name}", &[("name", "Ann".into())])`.
pub fn msg(english: &str, vars: &[(&str, Value)]) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("t".into(), Value::from(english));
    if !vars.is_empty() {
        m.insert(
            "v".into(),
            Value::Object(
                vars.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            ),
        );
    }
    Value::Object(m)
}
/// A count message to render later (`{count}` is filled), as `trn`.
pub fn msgn(count: i64, one: &str, other: &str, vars: &[(&str, Value)]) -> Value {
    let mut m = msg(one, vars);
    m["n"] = Value::from(count);
    m["o"] = Value::from(other);
    m
}
/// Parts joined with `sep` when rendered.
pub fn join(parts: Vec<Value>, sep: &str) -> Value {
    serde_json::json!({ "j": parts, "s": sep })
}
/// A short date (month 1–12, day of month).
pub fn date(month: u32, day: u32) -> Value {
    serde_json::json!({ "d": [month, day] })
}

/// "Dec 21" in `lang`'s short form (the app's Intl month: "short", day: "numeric").
pub fn short_date(lang: &str, month: u32, day: u32) -> String {
    let i = (month.clamp(1, 12) - 1) as usize;
    let m = |names: [&'static str; 12]| -> &'static str { names[i] };
    match lang {
        "de" => format!(
            "{day}. {}",
            m([
                "Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sept.", "Okt.",
                "Nov.", "Dez."
            ])
        ),
        "fr" => format!(
            "{day} {}",
            m([
                "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.",
                "nov.", "déc."
            ])
        ),
        "es" => format!(
            "{day} {}",
            m([
                "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"
            ])
        ),
        "it" => format!(
            "{day} {}",
            m([
                "gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic"
            ])
        ),
        "nl" => format!(
            "{day} {}",
            m([
                "jan", "feb", "mrt", "apr", "mei", "jun", "jul", "aug", "sep", "okt", "nov", "dec"
            ])
        ),
        "pt" => format!(
            "{day} de {}",
            m([
                "jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.",
                "nov.", "dez."
            ])
        ),
        "sv" => format!(
            "{day} {}",
            m([
                "jan.", "feb.", "mars", "apr.", "maj", "juni", "juli", "aug.", "sep.", "okt.",
                "nov.", "dec."
            ])
        ),
        "da" => format!(
            "{day}. {}",
            m([
                "jan.", "feb.", "mar.", "apr.", "maj", "jun.", "jul.", "aug.", "sep.", "okt.",
                "nov.", "dec."
            ])
        ),
        "no" => format!(
            "{day}. {}",
            m([
                "jan.", "feb.", "mar.", "apr.", "mai", "jun.", "jul.", "aug.", "sep.", "okt.",
                "nov.", "des."
            ])
        ),
        "fi" => format!("{day}.{month}."),
        "ja" => format!("{month}月{day}日"),
        _ => format!(
            "{} {day}",
            m([
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"
            ])
        ),
    }
}

/// A stored message in `lang` (a plain string is shown as is; anything else unknown → empty).
pub fn render(lang: &str, v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Number(n) => n.to_string(),
        Value::Object(o) => {
            if let Some(parts) = o.get("j").and_then(Value::as_array) {
                let sep = o.get("s").and_then(Value::as_str).unwrap_or("");
                return parts
                    .iter()
                    .map(|p| render(lang, p))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(sep);
            }
            if let Some(d) = o.get("d").and_then(Value::as_array) {
                let n = |i: usize| d.get(i).and_then(Value::as_u64).unwrap_or(1) as u32;
                return short_date(lang, n(0), n(1));
            }
            let Some(t) = o.get("t").and_then(Value::as_str) else {
                return String::new();
            };
            let vars: Vec<(String, String)> = o
                .get("v")
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .map(|(k, x)| (k.clone(), render(lang, x)))
                        .collect()
                })
                .unwrap_or_default();
            let vars: Vec<(&str, &str)> =
                vars.iter().map(|(k, x)| (k.as_str(), x.as_str())).collect();
            match o.get("n").and_then(Value::as_i64) {
                Some(n) => trn(
                    lang,
                    n,
                    t,
                    o.get("o").and_then(Value::as_str).unwrap_or(t),
                    &vars,
                ),
                None => tr(lang, t, &vars),
            }
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn falls_back_to_english_and_fills() {
        assert_eq!(tr("en", "Saved {name}", &[("name", "Ann")]), "Saved Ann");
        assert_eq!(
            tr("de", "No such English text {x}", &[("x", "1")]),
            "No such English text 1"
        );
        assert_eq!(
            trn("en", 2, "{count} card", "{count} cards", &[]),
            "2 cards"
        );
        assert_eq!(lang_from(Some("nb-NO")), "no");
        assert_eq!(lang_from(Some("zz")), "en");
        assert!(tr("xx", "Hi {name}", &[("name", "A")]).starts_with("[Hí A"));
    }
    #[test]
    fn messages_render_later() {
        let m = msg(
            "{who} replied {when}",
            &[("who", "Dana".into()), ("when", date(12, 21))],
        );
        assert_eq!(render("en", &m), "Dana replied Dec 21");
        assert_eq!(short_date("de", 12, 21), "21. Dez.");
        let n = msgn(
            2,
            "{count} card at {co}",
            "{count} cards at {co}",
            &[("co", "B".into())],
        );
        assert_eq!(render("en", &n), "2 cards at B");
        assert_eq!(
            render("en", &join(vec!["a".into(), msg("b", &[])], ". ")),
            "a. b"
        );
        assert_eq!(render("de", &Value::from("as is")), "as is");
    }
    #[test]
    fn every_catalog_parses() {
        for (l, s) in FILES {
            assert!(
                serde_json::from_str::<Value>(s)
                    .map(|v| v.is_object())
                    .unwrap_or(false),
                "{l}.json isn't a JSON object"
            );
        }
    }
}
