//! The influencer price form (the app's `pipeline/b/price-links.ts`): each influencer asked for a price gets a private
//! link; the small page behind it takes their price, what it's for and a note, and puts it in the finder as "From the
//! form". The page knows only the token: the asking company's name and the person's first name, nothing else.
use super::playbook_data::{finder_of, playbook_of, save_people};
use super::{R, pb};
use crate::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Row};

/// `pl_` and 22 base64url characters.
fn token_ok(t: &str) -> bool {
    t.len() == 25
        && t.starts_with("pl_")
        && t[3..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A link for each person (made once, kept): key → token.
pub async fn links_for(
    db: &PgPool,
    company: &str,
    playbook: &str,
    keys: &[String],
) -> R<Vec<(String, String)>> {
    if keys.is_empty() {
        return Ok(vec![]);
    }
    use base64::Engine;
    let rows: Vec<Value> = keys
        .iter()
        .map(|k| {
            let t = base64::engine::general_purpose::URL_SAFE_NO_PAD
                .encode(crate::abm_linkedin::util::rand_bytes::<16>());
            json!({ "token": format!("pl_{}", js::slice(&t, 22)), "key": k })
        })
        .collect();
    sqlx::query(
        "insert into price_links (token, company_id, playbook_id, person_key) select x.token, $1::uuid, $2, x.key from jsonb_to_recordset($3::jsonb) as x(token text, key text)
         on conflict (company_id, playbook_id, person_key) do nothing",
    )
    .bind(company)
    .bind(playbook)
    .bind(crate::wh::store::stringify(&Value::Array(rows)))
    .execute(db)
    .await?;
    let got = sqlx::query("select token, person_key from price_links where company_id = $1::uuid and playbook_id = $2 and person_key = any($3::text[])")
        .bind(company)
        .bind(playbook)
        .bind(keys.to_vec())
        .fetch_all(db)
        .await?;
    Ok(got
        .iter()
        .map(|r| (r.get("person_key"), r.get("token")))
        .collect())
}

/// What the page shows for a link, or None (unknown, or the playbook is gone).
pub async fn price_ask(db: &PgPool, token: &str) -> R<Option<Value>> {
    if token == "demo" {
        return Ok(Some(
            json!({ "first": "Maya", "company": "Fernway", "offer": "contract software for small legal teams", "by": "Jan 12" }),
        ));
    }
    if !token_ok(token) {
        return Ok(None);
    }
    let Some(l) =
        sqlx::query("select company_id::text as company_id, playbook_id, person_key from price_links where token = $1")
            .bind(token)
            .fetch_optional(db)
            .await?
    else {
        return Ok(None);
    };
    let (co, pid, key): (String, String, String) = (
        l.get("company_id"),
        l.get("playbook_id"),
        l.get("person_key"),
    );
    let Some(p) = playbook_of(db, &co, &pid).await? else {
        return Ok(None);
    };
    if !js::truthy(&p["goal"]) {
        return Ok(None);
    }
    let (_, people) = finder_of(db, &co, &pid).await?;
    let Some(person) = people.into_iter().find(|x| js::string(&x["key"]) == key) else {
        return Ok(None);
    };
    let c = super::playbook_data::docs_of(db, &co, "frame.COMPANY")
        .await?
        .into_iter()
        .next()
        .map(|d| d["value"].clone())
        .filter(|v| !v.is_null())
        .unwrap_or_else(|| json!({}));
    let mut m = Map::new();
    let name = js::string(&person["name"]);
    m.insert("first".into(), json!(name.split(' ').next().unwrap_or("")));
    m.insert(
        "company".into(),
        if c["name"].is_null() {
            json!("Our company")
        } else {
            c["name"].clone()
        },
    );
    let pitch = if c["pitch"].is_null() {
        String::new()
    } else {
        js::string(&c["pitch"])
    };
    m.insert(
        "offer".into(),
        json!(pitch.strip_suffix('.').unwrap_or(&pitch)),
    );
    if js::truthy(&p["goal"]["by"]) {
        m.insert(
            "by".into(),
            json!(pb::short_date(
                &js::string(&p["goal"]["by"]),
                chrono::Utc::now()
            )),
        );
    }
    if js::truthy(&person["price"]) && person["from"] == "form" {
        let mut a = Map::new();
        a.insert("price".into(), person["price"].clone());
        if js::truthy(&person["format"]) {
            a.insert("format".into(), person["format"].clone());
        }
        m.insert("answered".into(), Value::Object(a));
    }
    Ok(Some(Value::Object(m)))
}

/// Their answer: price in dollars, what it's for, an optional note. Corrections allowed up to 5 times. Err: what the
/// form says back.
pub async fn answer_price(db: &PgPool, token: &str, b: &Value) -> R<Result<(), String>> {
    let price_text = if b["price"].is_null() {
        String::new()
    } else {
        js::string(&b["price"])
    };
    let price = pb::dollars(&price_text);
    let no = b["no"] == true;
    if !no && price.is_none() {
        return Ok(Err("Type your price in dollars, like 300 or 1,200".into()));
    }
    if token == "demo" {
        return Ok(Ok(()));
    }
    if !token_ok(token) {
        return Ok(Err("This link isn't valid".into()));
    }
    let Some(l) = sqlx::query("select company_id::text as company_id, playbook_id, person_key, answers from price_links where token = $1")
        .bind(token)
        .fetch_optional(db)
        .await?
    else {
        return Ok(Err("This link isn't valid".into()));
    };
    let (co, pid, key): (String, String, String) = (
        l.get("company_id"),
        l.get("playbook_id"),
        l.get("person_key"),
    );
    if l.get::<i32, _>("answers") >= 5 {
        return Ok(Err("We have your answer already, thanks".into()));
    }
    let format = ["quote", "post", "thread"]
        .into_iter()
        .find(|f| b["format"].as_str() == Some(*f));
    let note_text = if b["note"].is_null() {
        String::new()
    } else {
        js::string(&b["note"])
    };
    let note = js::slice(
        js::trim(&crate::search::jre(r"\s+", "g").replace_all(&note_text, " ")),
        400,
    );
    let (_, people) = finder_of(db, &co, &pid).await?;
    let Some(p) = people.into_iter().find(|x| js::string(&x["key"]) == key) else {
        return Ok(Err("This link isn't valid".into()));
    };
    let mut next = p.as_object().cloned().unwrap_or_default();
    if no {
        next.insert("state".into(), json!("no"));
    } else {
        let st = if p["state"] == "picked" {
            "picked"
        } else {
            "price"
        };
        next.insert("state".into(), json!(st));
        next.insert("price".into(), js::jnum(price.unwrap_or(0.)));
        if let Some(f) = format {
            next.insert("format".into(), json!(f));
        }
    }
    next.insert("from".into(), json!("form"));
    if !note.is_empty() {
        next.insert("note".into(), json!(note));
    }
    save_people(db, &co, &pid, &[Value::Object(next)], false).await?;
    sqlx::query(
        "update price_links set answers = answers + 1, answered_at = now() where token = $1",
    )
    .bind(token)
    .execute(db)
    .await?;
    Ok(Ok(()))
}
