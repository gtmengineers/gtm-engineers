//! Search's tracked keywords and AI prompts (the app's `pipeline/actions/search.ts` track, untrack, addPrompts,
//! removePrompts): the screen's actions and the customer's AI (company tools) both call these. A removed keyword or
//! prompt is set aside, so adding it again brings back its history (and stops Monday's paid check while it's off).
use super::Error;
use super::records::{self, Rec};
use crate::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::PgPool;

type R = Result<Value, Error>;
fn bad(m: impl Into<String>) -> Error {
    Error::Bad(m.into())
}
fn g<'a>(b: &'a Value, k: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    match b {
        Value::Object(m) => m.get(k).unwrap_or(&NULL),
        _ => &NULL,
    }
}

/// Move records to another kind, keeping their doc (a removed keyword or prompt is set aside, so adding it again
/// brings back its history). A key already in `to` is replaced. Returns the keys moved.
/// Inside the caller's transaction (which has called `runs::owned_in`).
async fn move_records(
    db: &mut sqlx::PgConnection,
    company: &str,
    from: &str,
    to: &str,
    keys: &[String],
) -> Result<Vec<String>, sqlx::Error> {
    if keys.is_empty() {
        return Ok(vec![]);
    }
    sqlx::query("delete from wh.records where company_id = $1::uuid and kind = $2 and key = any($3::text[]) and exists (select 1 from wh.records r where r.company_id = $1::uuid and r.kind = $4 and r.key = wh.records.key)")
        .bind(company)
        .bind(to)
        .bind(keys)
        .bind(from)
        .execute(&mut *db)
        .await?;
    sqlx::query_scalar("update wh.records set kind = $3, updated_at = now() where company_id = $1::uuid and kind = $2 and key = any($4::text[]) returning key")
        .bind(company)
        .bind(from)
        .bind(to)
        .bind(keys)
        .fetch_all(&mut *db)
        .await
}

/// One transaction for a whole track/untrack: checked against a chat tool call's guard (a stopped run or a lost lease
/// writes nothing) and committed with the call's applied mark, so a replay after a crash never repeats it.
async fn begin(db: &PgPool) -> Result<sqlx::Transaction<'static, sqlx::Postgres>, sqlx::Error> {
    let mut tx = db.begin().await?;
    super::runs::owned_in(&mut tx).await?;
    Ok(tx)
}

/// `[...new Set(list.map(f).filter(Boolean))]` over a body array (none when it isn't one).
fn unique(v: &Value, f: impl Fn(&Value) -> String) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for x in v.as_array().map(Vec::as_slice).unwrap_or(&[]) {
        let s = f(x);
        if !s.is_empty() && !out.contains(&s) {
            out.push(s);
        }
    }
    out
}
/// A keyword as typed or as the AI passed it, cleaned: spaces collapsed and the sentence's punctuation around it
/// dropped ("clay alternative." → "clay alternative", "\"ai sdr\"," → "ai sdr"). What's inside stays ("node.js"),
/// and so do marks that are part of a name at its end ("c++", "c#").
pub fn keyword(raw: &str) -> String {
    const AROUND: &[char] = &[
        '.', ',', ';', ':', '!', '?', '"', '\'', '`', '“', '”', '‘', '’', '«', '»', '(', ')', '[',
        ']', '{', '}', '<', '>', '…', '*', '_', '|', '¡', '¿',
    ];
    let one: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    one.trim_matches(|c: char| c.is_whitespace() || AROUND.contains(&c))
        .to_owned()
}

/// `{ added, restored?, already? }`.
fn counts(asked: usize, fresh: usize, back: usize, first: &str) -> Value {
    let mut m = Map::new();
    m.insert(first.into(), json!(fresh + back));
    if back > 0 {
        m.insert("restored".into(), json!(back));
    }
    if asked > fresh + back {
        m.insert("already".into(), json!(asked - fresh - back));
    }
    Value::Object(m)
}

pub async fn track(db: &PgPool, co: &str, b: &Value) -> R {
    let country = match g(b, "country") {
        // Not said: the company's own country; not known yet either: left open, and the check asks.
        Value::Null => crate::market::company(db, co)
            .await
            .map_or_else(|_| String::new(), |p| p.name.to_owned()),
        v => {
            let c = js::string(v);
            crate::market::place(&c, "").map_err(bad)?.name.to_owned()
        }
    };
    let have: Vec<String> = records::of_kind(db, co, "tracked")
        .await?
        .into_iter()
        .map(|r| r.key)
        .collect();
    let ideas: Vec<(String, Value)> = records::of_kind(db, co, "kw_research")
        .await?
        .iter()
        .map(|r| {
            (
                js::tpl(&r.doc["keyword"]).to_lowercase(),
                r.doc["sv"].clone(),
            )
        })
        .collect();
    let asked = unique(g(b, "keywords"), |k| keyword(&js::string(k)));
    if asked.is_empty() {
        return Err(bad("Type at least one keyword"));
    }
    if asked.len() > 500 {
        return Err(bad(format!(
            "That's {} keywords · add up to 500 at a time",
            asked.len()
        )));
    }
    let want: Vec<String> = asked
        .iter()
        .map(|k| k.to_lowercase())
        .filter(|k| !have.contains(k))
        .collect();
    let mut tx = begin(db).await?;
    let back = move_records(&mut tx, co, "tracked_off", "tracked", &want).await?;
    let fresh: Vec<&String> = asked
        .iter()
        .filter(|k| {
            let l = k.to_lowercase();
            !have.contains(&l) && !back.contains(&l)
        })
        .collect();
    // One keyword typed in two casings is one row (its key): the last one typed wins. The app put both in one
    // upsert and Postgres refused it (a 500).
    let fresh: Vec<&String> = fresh
        .iter()
        .enumerate()
        .filter(|(i, k)| {
            let l = k.to_lowercase();
            !fresh[i + 1..].iter().any(|x| x.to_lowercase() == l)
        })
        .map(|(_, k)| *k)
        .collect();
    let n = fresh.len() as i32;
    let recs: Vec<Rec> = fresh
        .iter()
        .enumerate()
        .map(|(i, kw)| {
            let l = kw.to_lowercase();
            // The last idea with this keyword wins (a Map built from the list).
            let sv = ideas.iter().rev().find(|(k, _)| *k == l).map_or(json!(0), |(_, v)| v.clone());
            let sv = if sv.is_null() { json!(0) } else { sv };
            Rec {
                key: l,
                sort: -1 - n + i as i32,
                doc: json!({ "kw": kw, "change": 0, "sv": sv, "serp": "Checked on Monday", "country": country, "spark": "" }),
            }
        })
        .collect();
    records::put_in(&mut tx, co, "search", "tracked", &recs, false).await?;
    tx.commit().await?;
    Ok(counts(asked.len(), fresh.len(), back.len(), "added"))
}

pub async fn untrack(db: &PgPool, co: &str, b: &Value) -> R {
    let keys = unique(g(b, "keywords"), |k| keyword(&js::string(k)).to_lowercase());
    if keys.is_empty() {
        return Err(bad("Say which keywords to remove"));
    }
    // A keyword saved before keywords were cleaned ("clay alternative.") goes too.
    let mut asked = keys.clone();
    for k in unique(g(b, "keywords"), |k| {
        js::trim(&js::string(k)).to_lowercase()
    }) {
        if !asked.contains(&k) {
            asked.push(k);
        }
    }
    let mut tx = begin(db).await?;
    let gone = move_records(&mut tx, co, "tracked", "tracked_off", &asked).await?;
    tx.commit().await?;
    let gone: Vec<String> = gone.iter().map(|k| keyword(k)).collect();
    let mut m = Map::new();
    m.insert("removed".into(), json!(gone.len()));
    let missing: Vec<&String> = keys.iter().filter(|k| !gone.contains(k)).collect();
    if !missing.is_empty() {
        m.insert("notTracked".into(), json!(missing));
    }
    Ok(Value::Object(m))
}

/// `Date.now().toString(36)`.
fn base36(mut n: u64) -> String {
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

pub async fn add_prompts(db: &PgPool, co: &str, b: &Value) -> R {
    let text = |r: &Rec| js::trim(&js::tpl(&r.doc["p"])).to_lowercase();
    let have: Vec<String> = records::of_kind(db, co, "prompt")
        .await?
        .iter()
        .map(text)
        .collect();
    let asked = unique(g(b, "prompts"), |k| {
        js::slice(js::trim(&js::string(k)), 300)
    });
    if asked.is_empty() {
        return Err(bad("Type at least one prompt"));
    }
    let off: Vec<Rec> = records::of_kind(db, co, "prompt_off")
        .await?
        .into_iter()
        .filter(|r| {
            let t = text(r);
            asked.iter().any(|p| p.to_lowercase() == t) && !have.contains(&t)
        })
        .collect();
    let keys: Vec<String> = off.iter().map(|r| r.key.clone()).collect();
    let mut tx = begin(db).await?;
    let back = move_records(&mut tx, co, "prompt_off", "prompt", &keys).await?;
    let back_text: Vec<String> = off
        .iter()
        .filter(|r| back.contains(&r.key))
        .map(text)
        .collect();
    let fresh: Vec<&String> = asked
        .iter()
        .filter(|p| {
            let l = p.to_lowercase();
            !have.contains(&l) && !back_text.contains(&l)
        })
        .take(200)
        .collect();
    let at = base36(chrono::Utc::now().timestamp_millis().max(0) as u64);
    let n = fresh.len() as i32;
    let recs: Vec<Rec> = fresh
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let id = format!("p{at}{i}");
            Rec {
                key: id.clone(),
                sort: -1 - n + i as i32,
                doc: json!({ "id": id, "p": p, "topic": "", "chatgpt": "Checked on Monday", "gemini": "Checked on Monday", "overview": "Checked on Monday", "vol": "" }),
            }
        })
        .collect();
    records::put_in(&mut tx, co, "search", "prompt", &recs, false).await?;
    tx.commit().await?;
    Ok(counts(asked.len(), fresh.len(), back.len(), "added"))
}

pub async fn remove_prompts(db: &PgPool, co: &str, b: &Value) -> R {
    let want = unique(g(b, "prompts"), |k| js::trim(&js::string(k)).to_lowercase());
    if want.is_empty() {
        return Err(bad("Say which prompts to remove"));
    }
    let keys: Vec<String> = records::of_kind(db, co, "prompt")
        .await?
        .into_iter()
        .filter(|r| want.contains(&js::trim(&js::tpl(&r.doc["p"])).to_lowercase()))
        .map(|r| r.key)
        .collect();
    let mut tx = begin(db).await?;
    let gone = move_records(&mut tx, co, "prompt", "prompt_off", &keys).await?;
    tx.commit().await?;
    Ok(json!({ "removed": gone.len() }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_are_base36_like_the_app() {
        assert_eq!(base36(0), "0");
        assert_eq!(base36(35), "z");
        assert_eq!(base36(36), "10");
    }

    #[test]
    fn keywords_lose_the_punctuation_around_them() {
        assert_eq!(keyword("clay alternative."), "clay alternative");
        assert_eq!(keyword("  \"ai sdr\",  "), "ai sdr");
        assert_eq!(keyword("“gtm   engineering”!"), "gtm engineering");
        assert_eq!(keyword("best crm?"), "best crm");
        assert_eq!(keyword("(clay vs apollo);"), "clay vs apollo");
        assert_eq!(keyword("node.js."), "node.js");
        assert_eq!(keyword("c++"), "c++");
        assert_eq!(keyword("learn c#."), "learn c#");
        assert_eq!(keyword("..."), "");
    }
}
