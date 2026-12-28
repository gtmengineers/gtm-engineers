//! The rest of a site read: pages the site lists past the first [`NOW_PAGES`](super::site_digest::NOW_PAGES) (or not
//! reached in the first run's time) are read by a `site.readRest` job, several at a time. What's left is kept in one
//! record (`frame.SITE_UNREAD`) that shrinks as pages are kept, so a restart (the job is queued again) carries on where
//! it stopped. The first read's progress card shows the count going up and says when it's done; `site_pages` lists
//! what's still unread.
use super::site_digest::Page;
use super::site_first::{
    AT_ONCE, FetchFn, MAX_LISTED, links_in, looks_like_html, page_text, thousands, title_of,
};
use super::{Error, R};
use futures::stream::{self, StreamExt};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashSet;

/// The job kind.
pub const JOB: &str = "site.readRest";
/// The record of pages listed but not read yet.
pub const KIND: &str = "frame.SITE_UNREAD";
const AREA: &str = "site";
/// Pages fetched before what's left is saved again.
const BATCH: usize = 50;

/// After the first run's read: keep what it didn't read and queue the job (nothing when every page was read).
pub async fn queue(
    db: &PgPool,
    company: &str,
    read_id: &str,
    site: &str,
    base: &str,
    later: &[(String, &'static str)],
) -> R<()> {
    if later.is_empty() {
        // A new read that read everything: no old "still reading" left on the card.
        super::records::put_list(db, company, AREA, KIND, &[]).await?;
        return Ok(());
    }
    let paths: Vec<Value> = later.iter().map(|(p, k)| json!([p, k])).collect();
    let v = json!({
        "id": read_id, "site": site, "base": base, "total": later.len(), "done": 0, "failed": [],
        "state": "queued", "paths": paths,
    });
    super::records::put_one(db, company, AREA, KIND, v).await?;
    super::jobs::enqueue(
        db,
        company,
        JOB,
        &json!({ "site": site }),
        super::jobs::Opts {
            why: Some("event"),
            ..Default::default()
        },
    )
    .await?;
    Ok(())
}

async fn unread(db: &PgPool, company: &str) -> R<Option<Value>> {
    Ok(super::records::get(db, company, KIND, "=")
        .await?
        .map(|d| d["value"].clone())
        .filter(Value::is_object))
}

/// `site.readRest`: read every page still unread, keeping each as it comes. The note says what was read.
pub async fn run(db: &PgPool, company: &str, fetch: &FetchFn) -> R<String> {
    let Some(mut v) = unread(db, company).await? else {
        return Ok("Nothing left to read on the site".into());
    };
    let site = v["site"].as_str().unwrap_or_default().to_owned();
    let base = v["base"].as_str().unwrap_or_default().to_owned();
    if base.is_empty() {
        return Err(Error::Bad(
            "The site's address is missing · read the site again".into(),
        ));
    }
    v["state"] = json!("reading");
    super::records::put_one(db, company, AREA, KIND, v.clone()).await?;
    // Every path already known (kept, waiting or failed): a link found on a page read here that isn't one is a page
    // the site added or only links from inside, read in this same job so nothing listed is left unread.
    let mut seen: HashSet<String> = super::site_pages::list(db, company)
        .await
        .into_iter()
        .map(|r| r.0)
        .collect();
    seen.insert("/".into());
    for x in v["paths"].as_array().into_iter().flatten() {
        if let Some(p) = x[0].as_str() {
            seen.insert(p.to_owned());
        }
    }
    for x in v["failed"].as_array().into_iter().flatten() {
        if let Some(p) = x.as_str() {
            seen.insert(p.to_owned());
        }
    }
    loop {
        let left: Vec<(String, String)> = v["paths"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| {
                        Some((
                            x[0].as_str()?.to_owned(),
                            x[1].as_str().unwrap_or("other").to_owned(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        if left.is_empty() {
            break;
        }
        let batch: Vec<(String, String)> = left.iter().take(BATCH).cloned().collect();
        let got: Vec<(String, String, Option<super::site_first::Fetched>)> = stream::iter(batch)
            .map(|(path, kind)| {
                let f = fetch.clone();
                let url = format!("{base}{path}");
                async move { (path, kind, f(url).await) }
            })
            .buffer_unordered(AT_ONCE)
            .collect()
            .await;
        let mut done = v["done"].as_u64().unwrap_or(0);
        let mut failed: Vec<Value> = v["failed"].as_array().cloned().unwrap_or_default();
        let mut found: Vec<Value> = vec![];
        for (path, _, f) in &got {
            match f.as_ref().filter(|f| looks_like_html(&f.html)) {
                Some(f) => {
                    let from = if f.url.is_empty() {
                        format!("{base}{path}")
                    } else {
                        f.url.clone()
                    };
                    for p in links_in(&f.html, &from, &site) {
                        if seen.len() >= MAX_LISTED {
                            break;
                        }
                        if seen.insert(p.clone()) {
                            found.push(json!([p, super::site_digest::kind_of(&p)]));
                        }
                    }
                    let page = Page {
                        path: path.clone(),
                        kind: super::site_digest::kind_of(path),
                        title: title_of(&f.html),
                        text: page_text(&f.html, 120_000),
                        html: String::new(),
                    };
                    super::site_pages::save_one(db, company, &site, &page).await;
                    done += 1;
                }
                // A dead link: no such page, so nothing failed.
                None if f.as_ref().is_some_and(|f| f.html.is_empty()) => {}
                None => failed.push(json!(path)),
            }
        }
        let mut rest: Vec<Value> = left
            .iter()
            .skip(BATCH)
            .map(|(p, k)| json!([p, k]))
            .collect();
        if !found.is_empty() {
            v["total"] = json!(v["total"].as_u64().unwrap_or(0) + found.len() as u64);
            rest.append(&mut found);
        }
        v["paths"] = Value::Array(rest);
        v["done"] = json!(done);
        v["failed"] = Value::Array(failed);
        super::records::put_one(db, company, AREA, KIND, v.clone()).await?;
    }
    v["state"] = json!("done");
    v["at"] = json!(chrono::Utc::now().to_rfc3339());
    super::records::put_one(db, company, AREA, KIND, v.clone()).await?;
    let done = v["done"].as_u64().unwrap_or(0) as usize;
    let failed = v["failed"].as_array().map_or(0, Vec::len);
    let mut note = format!("Read the other {} pages of {site}", thousands(done));
    if failed > 0 {
        note.push_str(&format!(" · {} wouldn't open", thousands(failed)));
    }
    Ok(note)
}

/// Adds the background read to a site read's view (the same progress card): `read` counts the pages read since,
/// `rest` the pages still to read, `restState` queued | reading | done, and a line when it's done.
pub async fn add_to_view(db: &PgPool, company: &str, out: &mut Value) {
    let row = sqlx::query_as::<_, (String, i64, i64, i64, String)>(
        "select coalesce(doc->'value'->>'id', ''), coalesce((doc->'value'->>'done')::bigint, 0),
                coalesce(jsonb_array_length(doc->'value'->'paths')::bigint, 0), coalesce(jsonb_array_length(doc->'value'->'failed')::bigint, 0),
                coalesce(doc->'value'->>'state', '')
           from wh.records where company_id::text = $1 and kind = $2 and key = '='",
    )
    .bind(company)
    .bind(KIND)
    .fetch_optional(db)
    .await;
    let (id, done, left, failed, state) = match row {
        Ok(Some(r)) => r,
        Ok(None) => return,
        Err(e) => {
            eprintln!("[site rest] view: {e}");
            return;
        }
    };
    if out["id"].as_str() != Some(id.as_str()) || !out["progress"].is_object() {
        return;
    }
    let p = &mut out["progress"];
    let read = p["read"].as_i64().unwrap_or(0) + done;
    p["read"] = json!(read);
    p["rest"] = json!(left);
    p["restState"] = json!(state);
    p["restFailed"] = json!(failed);
    if state == "done"
        && let Some(lines) = out["lines"].as_array_mut()
    {
        lines.push(json!(format!(
            "Read the other {} pages in the background · {} pages read in all",
            thousands(done as usize),
            thousands(read as usize)
        )));
    }
}

/// For `site_pages`: how many listed pages are still unread, and the first few (path, kind).
pub async fn unread_list(db: &PgPool, company: &str, n: usize) -> (usize, Vec<(String, String)>) {
    let Ok(Some(v)) = unread(db, company).await else {
        return (0, vec![]);
    };
    let a = v["paths"].as_array().cloned().unwrap_or_default();
    let first = a
        .iter()
        .take(n)
        .filter_map(|x| {
            Some((
                x[0].as_str()?.to_owned(),
                x[1].as_str().unwrap_or("other").to_owned(),
            ))
        })
        .collect();
    (a.len(), first)
}
