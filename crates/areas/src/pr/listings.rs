//! Listings (Node `pipeline/pr/listings.ts`): the company's G2 and Capterra profiles read through the gateway against the
//! 10-review bar; a review-request email drafted on the AI for them to send; "best X" lists they're missing from (the
//! search results for "best <category> software" plus pages AI answers cite); the Product Hunt checklist and awards.

use super::data::{Spend, host_of, read_page, reviews_of, serp};
use super::journalists::{NewArticle, NewJournalist, upsert_journalist};
use super::settings::{Profile, get_settings, profile_for, spread};
use super::util::{iso_of, no_dashes, rid, slice16, truthy, txt, unfence};
use super::{A, Pr, PrError, R, exec, one, rows};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

pub const REVIEW_BAR: i64 = 10;
const MAX_LIST_READS: usize = 6;

fn listy(s: &str) -> bool {
    static L: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?-u:\b)(best|top\s*[0-9]*|alternatives?|tools|software|platforms?|apps?|vs\.?|compared|review(s|ed)?)(?-u:\b)").expect("re")
    });
    L.is_match(s)
}

fn empty() -> Value {
    json!({ "reviews": [], "ask": { "text": "", "state": "none", "at": null }, "ph": [], "awards": {} })
}
pub async fn get_doc(pr: &Pr, company: &str) -> R<Value> {
    let d = one(
        &pr.db,
        "select doc from pr_listings where company_id = $1",
        &[company.into()],
    )
    .await?
    .map(|r| r["doc"].clone())
    .unwrap_or(json!({}));
    let e = empty();
    let mut out = spread(&e, &d);
    out["ask"] = spread(&e["ask"], &d["ask"]);
    Ok(out)
}
async fn save_doc(pr: &Pr, company: &str, f: impl FnOnce(&mut Value)) -> R<Value> {
    let mut d = get_doc(pr, company).await?;
    f(&mut d);
    exec(
        &pr.db,
        "insert into pr_listings (company_id, doc, updated_at) values ($1,$2::jsonb,now()) on conflict (company_id) do update set doc = excluded.doc, updated_at = now()",
        &[company.into(), A::J(d.clone())],
    )
    .await?;
    Ok(d)
}

pub async fn get_listings(pr: &Pr, company: &str) -> R<Value> {
    let mut doc = get_doc(pr, company).await?;
    let s = get_settings(pr, company).await?;
    let lists = rows(
        &pr.db,
        "select * from pr_best_lists where company_id = $1 and state <> 'skipped' order by mentions_you nulls first, ai_cited desc, position nulls last limit 50",
        &[company.into()],
    )
    .await?;
    doc["g2Url"] = s["g2Url"].clone();
    doc["capterraUrl"] = s["capterraUrl"].clone();
    doc["category"] = s["category"].clone();
    doc["bar"] = json!(REVIEW_BAR);
    doc["bestLists"] = json!(lists
        .iter()
        .map(|b| json!({ "id": b["id"], "url": b["url"], "title": b["title"], "site": b["site"], "keyword": b["keyword"], "position": b["position"],
            "aiCited": b["ai_cited"], "author": b["author"], "authorId": b["author_id"], "mentionsYou": b["mentions_you"],
            "named": if b["named"].is_null() { json!([]) } else { b["named"].clone() }, "state": b["state"], "checkedAt": iso_of(&b["checked_at"]) }))
        .collect::<Vec<_>>());
    Ok(doc)
}

/// Read the G2 and Capterra profiles (about 1 cent; refunded when neither could be read).
pub async fn check_reviews(pr: &Pr, company: &str, user: &str) -> R<Value> {
    let s = get_settings(pr, company).await?;
    let sites: Vec<(&str, String)> = [
        ("G2", txt(&s["g2Url"])),
        ("Capterra", txt(&s["capterraUrl"])),
    ]
    .into_iter()
    .filter(|(_, u)| !u.is_empty())
    .collect();
    if sites.is_empty() {
        return Err(PrError::new(
            409,
            "Add your G2 or Capterra page in Settings",
        ));
    }
    let hold = pr
        .reserve(
            company,
            user,
            "pr.listings_check",
            &format!("reviews:{}", pr.today()),
        )
        .await?;
    let mut spend = Spend::default();
    let mut out = vec![];
    for (site, url) in sites {
        let page = read_page(pr, company, &url, &mut spend).await;
        let (count, rating) = page.as_ref().map_or((None, None), |p| reviews_of(&p.text));
        out.push(json!({ "site": site, "url": url, "count": count, "rating": rating, "checkedAt": pr.now_iso(), "ok": page.is_some() && count.is_some() }));
    }
    if out.iter().any(|r| r["ok"] == true) {
        pr.settle(&hold, spend.usd).await?;
    } else {
        pr.refund(&hold).await?;
    }
    save_doc(pr, company, |d| d["reviews"] = json!(out)).await
}

// ---- the review request (they send it) ------------------------------------------------------------------------------

pub async fn draft_ask(pr: &Pr, company: &str, user: &str) -> R<()> {
    save_doc(pr, company, |d| d["ask"]["state"] = json!("writing")).await?;
    pr.enqueue(
        "pr_ask_draft",
        json!({ "companyId": company, "userId": user }),
        Some(format!("pr_ask_draft:{company}")),
    )
    .await
}
pub async fn run_ask_draft(pr: &Pr, company: &str, user: &str) -> R<()> {
    let p = profile_for(pr, company).await?;
    let s = get_settings(pr, company).await?;
    let where_ = if truthy(&s["g2Url"]) {
        "G2"
    } else if truthy(&s["capterraUrl"]) {
        "Capterra"
    } else {
        "G2 or Capterra"
    };
    let system = [
        format!(
            "Write a short email asking a happy customer of {} to leave a review on {where_}. Signed by {}.",
            if p.company.is_empty() { "the company" } else { &p.company },
            if p.spokesperson.name.is_empty() { "the sender" } else { &p.spokesperson.name }
        ),
        "Under 90 words. Warm, plain, no pressure, no incentive (review sites forbid paying for reviews). Use {first name} and {review link} as placeholders exactly.".into(),
        "No em dashes. Reply with only the email: a subject line starting 'Subject: ', a blank line, then the body.".into(),
    ]
    .join("\n");
    let prompt = format!(
        "<company name=\"{}\">{}</company>\nBuyers: {}",
        p.company,
        p.offerings.join("; "),
        if p.buyers.is_empty() {
            "their customers"
        } else {
            &p.buyers
        }
    );
    match pr.write(user, company, &prompt, &system, 120_000).await {
        Ok((raw, used)) => {
            let text = slice16(no_dashes(&unfence(&raw)).trim(), 2000);
            let at = pr.now_iso();
            save_doc(
                pr,
                company,
                |d| d["ask"] = json!({ "text": text, "state": "ready", "at": at, "facts": used }),
            )
            .await?;
        }
        Err(e) => {
            let st = if e.not_connected {
                "waiting_ai"
            } else {
                "failed"
            };
            save_doc(pr, company, |d| d["ask"]["state"] = json!(st)).await?;
        }
    }
    Ok(())
}
pub async fn edit_ask(pr: &Pr, company: &str, text: &str) -> R<Value> {
    let t = slice16(text, 2000);
    save_doc(pr, company, |d| {
        d["ask"]["text"] = json!(t);
        d["ask"]["state"] = json!("ready");
    })
    .await
}

// ---- "best X" lists -------------------------------------------------------------------------------------------------

pub fn keyword_for(p: &Profile, category: &str) -> String {
    static SOFTWARE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?-u:\b)software(?-u:\b)").expect("re"));
    let base = [
        category.to_owned(),
        p.offerings.first().cloned().unwrap_or_default(),
        p.topics.first().cloned().unwrap_or_default(),
    ]
    .into_iter()
    .find(|x| !x.is_empty())
    .unwrap_or_default()
    .to_lowercase();
    let c = SOFTWARE.replace_all(&base, "").trim().to_owned();
    if c.is_empty() {
        String::new()
    } else {
        format!("best {c} software")
    }
}

struct Cand {
    url: String,
    title: String,
    pos: Option<i64>,
    ai: i64,
}

/// The lists buyers (and AI answers) read for the category, and whether each names the company.
pub async fn find_best_lists(pr: &Pr, company: &str, user: &str) -> R<Value> {
    static HTTP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://").expect("re"));
    let p = profile_for(pr, company).await?;
    let s = get_settings(pr, company).await?;
    let kw = keyword_for(&p, &txt(&s["category"]));
    if kw.is_empty() {
        return Err(PrError::new(
            409,
            "Add your category in Settings, e.g. contract management",
        ));
    }
    let place = crate::market::company(&pr.db, company)
        .await
        .map_err(|e| PrError::new(409, &e))?;
    let hold = pr
        .reserve(
            company,
            user,
            "pr.best_lists",
            &format!("best:{kw}:{}", pr.today()),
        )
        .await?;
    let mut spend = Spend::default();
    let organic = match serp(pr, company, &kw, place.name, place.lang).await {
        Ok((o, usd)) => {
            spend.usd += usd;
            o
        }
        Err(usd) => {
            spend.usd += usd;
            vec![]
        }
    };
    let cited = rows(
        &pr.db,
        "select s->>'url' as url, count(*)::int as n from ai_checks a, jsonb_array_elements(a.sources) s
         where a.company_id = $1 and a.week = (select max(week) from ai_checks where company_id = $1) and coalesce(s->>'url','') <> '' group by 1 order by 2 desc limit 30",
        &[company.into()],
    )
    .await
    .unwrap_or_default();
    let mine = host_of(&p.site);
    let mut cands: Vec<Cand> = vec![];
    for o in &organic {
        if host_of(&o.url) != mine && listy(&format!("{} {}", o.title, o.url)) {
            match cands.iter_mut().find(|c| c.url == o.url) {
                Some(c) => {
                    c.title = o.title.clone();
                    c.pos = Some(o.pos);
                    c.ai = 0;
                }
                None => cands.push(Cand {
                    url: o.url.clone(),
                    title: o.title.clone(),
                    pos: Some(o.pos),
                    ai: 0,
                }),
            }
        }
    }
    for c in &cited {
        let url = txt(&c["url"]);
        let spaced: String = url
            .chars()
            .map(|ch| {
                if matches!(ch, '-' | '_' | '/') {
                    ' '
                } else {
                    ch
                }
            })
            .collect();
        if !HTTP.is_match(&url) || host_of(&url) == mine || !listy(&spaced) {
            continue;
        }
        let n = c["n"].as_i64().unwrap_or(0);
        match cands.iter_mut().find(|x| x.url == url) {
            Some(have) => have.ai = n,
            None => cands.push(Cand {
                url,
                title: String::new(),
                pos: None,
                ai: n,
            }),
        }
    }
    if organic.is_empty() && cands.is_empty() {
        pr.refund(&hold).await?;
        return Err(PrError::new(
            503,
            "We couldn't read the search results this time. Try again in a few minutes.",
        ));
    }
    cands.sort_by(|a, b| {
        b.ai.cmp(&a.ai)
            .then(a.pos.unwrap_or(99).cmp(&b.pos.unwrap_or(99)))
    });
    let names: Vec<String> = [p.company.to_lowercase(), mine.clone()]
        .into_iter()
        .filter(|x| super::util::len16(x) > 2)
        .collect();
    for c in cands.iter().take(MAX_LIST_READS) {
        let page = read_page(pr, company, &c.url, &mut spend).await;
        let text = page
            .as_ref()
            .map(|p| p.text.to_lowercase())
            .unwrap_or_default();
        let named: Vec<String> = if page.is_some() {
            p.competitors
                .iter()
                .filter(|x| text.contains(&x.name))
                .map(|x| x.name.clone())
                .collect()
        } else {
            vec![]
        };
        let site = host_of(&c.url);
        let title = [
            c.title.clone(),
            page.as_ref().map(|p| p.title.clone()).unwrap_or_default(),
            c.url.clone(),
        ]
        .into_iter()
        .find(|t| !t.is_empty())
        .unwrap_or_default();
        let author = page.as_ref().map(|p| p.author.clone()).unwrap_or_default();
        let mut author_id = None;
        if !author.is_empty() {
            author_id = Some(
                upsert_journalist(
                    pr,
                    company,
                    NewJournalist {
                        name: &author,
                        outlet: &site,
                        outlet_domain: &site,
                        beat: &format!(
                            "Writes \"best\" lists · {}",
                            kw.strip_prefix("best ").unwrap_or(&kw)
                        ),
                        kind: "author",
                        source: &format!("Author of {}", c.url),
                    },
                    Some(NewArticle {
                        url: &c.url,
                        title: &title,
                        published_at: None,
                        source: &format!("\"{kw}\" results"),
                    }),
                )
                .await?,
            );
        }
        exec(
            &pr.db,
            "insert into pr_best_lists (id, company_id, url, title, site, keyword, position, ai_cited, author, author_id, mentions_you, named, checked_at)
             values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12::jsonb,$13::timestamptz) on conflict (company_id, url) do update set title = excluded.title, position = excluded.position, ai_cited = excluded.ai_cited,
             author = case when excluded.author <> '' then excluded.author else pr_best_lists.author end, author_id = coalesce(excluded.author_id, pr_best_lists.author_id),
             mentions_you = excluded.mentions_you, named = excluded.named, checked_at = excluded.checked_at,
             state = case when excluded.mentions_you and pr_best_lists.state in ('idea','pitched') then 'listed' else pr_best_lists.state end",
            &[
                rid("bl", pr.now_ms()).into(),
                company.into(),
                c.url.clone().into(),
                slice16(&title, 300).into(),
                site.into(),
                kw.clone().into(),
                A::OI(c.pos),
                A::I(c.ai),
                author.into(),
                A::O(author_id),
                A::OB(page.as_ref().map(|_| names.iter().any(|n| text.contains(n.as_str())))),
                A::J(json!(named)),
                A::O(page.as_ref().map(|_| pr.now_iso())),
            ],
        )
        .await?;
    }
    pr.settle(&hold, spend.usd).await?;
    get_listings(pr, company).await
}

/// Pitch a list's author to be included: the same pitch flow, rules and press desk as journalists.
pub async fn pitch_author(pr: &Pr, company: &str, user: &str, id: &str) -> R<Value> {
    let Some(b) = one(
        &pr.db,
        "select * from pr_best_lists where id = $1 and company_id = $2",
        &[id.into(), company.into()],
    )
    .await?
    else {
        return Err(PrError::new(404, "Not found"));
    };
    if !truthy(&b["author_id"]) {
        return Err(PrError::new(409, "We couldn't find who wrote this list"));
    }
    if let Some(have) = one(
        &pr.db,
        "select id from pr_pitches where company_id = $1 and kind = 'author' and ref_id = $2",
        &[company.into(), id.into()],
    )
    .await?
    {
        return Ok(json!({ "pitchId": have["id"] }));
    }
    let title = txt(&b["title"]);
    let pid = super::pitches::create_pitch(
        pr,
        company,
        user,
        &json!({ "journalistIds": [b["author_id"]], "kind": "expert", "type": "author", "refId": id,
            "title": slice16(&format!("Get onto \"{title}\""), 120), "angleText": format!("Ask to be considered for the list \"{title}\"") }),
    )
    .await?;
    Ok(json!({ "pitchId": pid }))
}
pub async fn set_list_state(pr: &Pr, company: &str, id: &str, state: &str) -> R<()> {
    exec(
        &pr.db,
        "update pr_best_lists set state = $3 where id = $1 and company_id = $2",
        &[id.into(), company.into(), state.into()],
    )
    .await?;
    Ok(())
}

// ---- Product Hunt and awards ----------------------------------------------------------------------------------------

pub async fn toggle_ph(pr: &Pr, company: &str, step: &str) -> R<Value> {
    save_doc(pr, company, |d| {
        let mut ph: Vec<Value> = d["ph"].as_array().cloned().unwrap_or_default();
        if ph.iter().any(|x| x == step) {
            ph.retain(|x| x != step);
        } else {
            ph.push(json!(slice16(step, 200)));
        }
        d["ph"] = json!(ph);
    })
    .await
}
pub async fn set_award(pr: &Pr, company: &str, id: &str, state: &str) -> R<Value> {
    save_doc(pr, company, |d| {
        if !d["awards"].is_object() {
            d["awards"] = json!({});
        }
        d["awards"][slice16(id, 80)] = json!(state);
    })
    .await
}
