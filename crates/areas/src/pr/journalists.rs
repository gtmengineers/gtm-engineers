//! Journalists, found by what they wrote lately (Node `pipeline/pr/journalists.ts`): a topic search reads recent news,
//! takes each article's byline (from the row, else the article read through the gateway), and keeps outlet, beat and
//! their last articles. Email only on request (about 2 cents, refunded on a miss). Don't pitch and GDPR erase live here.

use super::answers::COOL_DOWN_DAYS;
use super::data::{Spend, find_email, read_page, search_news};
use super::util::{iso_of, rid, slice16, txt};
use super::{A, Pr, PrError, R, exec, one, rows};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

pub use super::util::sha;
const MAX_BYLINE_READS: usize = 8;

/// Why someone can't be pitched now: Don't pitch (them, their address, its domain).
pub async fn blocked_why(
    pr: &Pr,
    company: &str,
    email: Option<&str>,
    dont_pitch: bool,
) -> R<Option<String>> {
    if dont_pitch {
        return Ok(Some("On your Don't pitch list".into()));
    }
    let e = email.unwrap_or("").to_lowercase();
    let vals: Vec<String> = [
        e.clone(),
        e.split('@').nth(1).unwrap_or("").to_owned(),
        if e.is_empty() { String::new() } else { sha(&e) },
    ]
    .into_iter()
    .filter(|x| !x.is_empty())
    .collect();
    if !vals.is_empty()
        && one(
            &pr.db,
            "select 1 as x from pr_dont_pitch where company_id = $1 and value = any($2) limit 1",
            &[company.into(), A::V(vals)],
        )
        .await?
        .is_some()
    {
        return Ok(Some("On your Don't pitch list".into()));
    }
    Ok(None)
}
/// "Pitched 3 days ago" when this company emailed them in the last 30 days, or has another pitch to them approved and
/// waiting (`except`: the message being looked at). A warning, not a stop.
pub async fn recent_pitch(
    pr: &Pr,
    company: &str,
    jid: &str,
    email: Option<&str>,
    except: &str,
) -> R<Option<String>> {
    let e = email.unwrap_or("").to_lowercase();
    if let Some(last) = last_pitched(pr, company, jid, &e).await? {
        let at = super::util::parse_date(&last).unwrap_or(0);
        let d = (pr.now_ms() - at).div_euclid(86_400_000);
        if d < COOL_DOWN_DAYS {
            return Ok(Some(if d == 0 {
                "Pitched today · another so soon may annoy them".to_owned()
            } else {
                format!(
                    "Pitched {d} day{} ago · another so soon may annoy them",
                    if d == 1 { "" } else { "s" }
                )
            }));
        }
    }
    let waiting = one(
        &pr.db,
        "select 1 as x from pr_pitch_msgs where company_id = $1 and id <> $4 and skipped is null and state in ('approved','queued','sending') and (journalist_id = $2 or ($3 <> '' and lower(to_email) = $3)) limit 1",
        &[company.into(), jid.into(), e.into(), except.into()],
    )
    .await?;
    Ok(waiting.map(|_| "Another pitch to them is already approved".to_owned()))
}
/// `blocked_why` for a journalist row.
pub async fn blocked_of(pr: &Pr, company: &str, j: &Value) -> R<Option<String>> {
    blocked_why(
        pr,
        company,
        j["email"].as_str(),
        super::util::truthy(&j["dont_pitch"]),
    )
    .await
}

/// The last time this company emailed them (any pitch, by record or address).
pub async fn last_pitched(pr: &Pr, company: &str, jid: &str, email: &str) -> R<Option<String>> {
    let r = one(
        &pr.db,
        "select max(sent_at) as at from pr_pitch_msgs where company_id = $1 and sent_at is not null and (journalist_id = $2 or ($3 <> '' and lower(to_email) = $3))",
        &[company.into(), jid.into(), email.to_lowercase().into()],
    )
    .await?;
    Ok(r.and_then(|r| iso_of(&r["at"]).as_str().map(str::to_owned)))
}

pub async fn to_rows(pr: &Pr, company: &str, js: &[Value]) -> R<Vec<Value>> {
    let ids: Vec<String> = js.iter().map(|r| txt(&r["id"])).collect();
    let arts = if ids.is_empty() {
        vec![]
    } else {
        rows(
            &pr.db,
            "select * from pr_articles where journalist_id = any($1) order by published_at desc nulls last, found_at desc",
            &[A::V(ids.clone())],
        )
        .await?
    };
    let lists = if ids.is_empty() {
        vec![]
    } else {
        rows(
            &pr.db,
            "select m.journalist_id, m.list_id from pr_list_members m join pr_lists l on l.id = m.list_id where l.company_id = $1 and m.journalist_id = any($2)",
            &[company.into(), A::V(ids)],
        )
        .await?
    };
    let mut out = vec![];
    for r in js {
        let id = &r["id"];
        let articles: Vec<Value> = arts
            .iter()
            .filter(|a| &a["journalist_id"] == id)
            .map(|a| json!({ "url": a["url"], "title": a["title"], "publishedAt": iso_of(&a["published_at"]), "source": a["source"], "foundAt": iso_of(&a["found_at"]) }))
            .collect();
        out.push(json!({
            "id": r["id"], "name": r["name"], "outlet": r["outlet"], "outletDomain": r["outlet_domain"], "beat": r["beat"], "kind": r["kind"],
            "email": r["email"], "emailStatus": r["email_status"], "emailSource": r["email_source"], "emailCheckedAt": iso_of(&r["email_checked_at"]),
            "source": r["source"], "foundAt": iso_of(&r["found_at"]), "notes": r["notes"], "dontPitch": r["dont_pitch"], "articles": articles,
            "lastPitched": last_pitched(pr, company, &txt(id), r["email"].as_str().unwrap_or("")).await?,
            "blocked": blocked_of(pr, company, r).await?,
            "recent": recent_pitch(pr, company, &txt(&r["id"]), r["email"].as_str(), "").await?,
            "lists": lists.iter().filter(|x| &x["journalist_id"] == id).map(|x| x["list_id"].clone()).collect::<Vec<_>>(),
        }));
    }
    Ok(out)
}

pub struct NewJournalist<'a> {
    pub name: &'a str,
    pub outlet: &'a str,
    pub outlet_domain: &'a str,
    pub beat: &'a str,
    pub kind: &'a str,
    pub source: &'a str,
}
pub struct NewArticle<'a> {
    pub url: &'a str,
    pub title: &'a str,
    pub published_at: Option<String>,
    pub source: &'a str,
}

/// Add (or refresh) a person we found, with the article we found them by.
pub async fn upsert_journalist(
    pr: &Pr,
    company: &str,
    j: NewJournalist<'_>,
    article: Option<NewArticle<'_>>,
) -> R<String> {
    let row = one(
        &pr.db,
        "insert into pr_journalists (id, company_id, name, outlet, outlet_domain, beat, kind, source, found_at) values ($1,$2,$3,$4,$5,$6,$7,$8,$9::timestamptz)
         on conflict (company_id, lower(name), outlet_domain) do update set beat = case when pr_journalists.beat = '' then excluded.beat else pr_journalists.beat end returning id",
        &[
            rid("jr", pr.now_ms()).into(),
            company.into(),
            slice16(j.name, 120).into(),
            slice16(j.outlet, 120).into(),
            j.outlet_domain.into(),
            slice16(j.beat, 120).into(),
            j.kind.into(),
            slice16(j.source, 600).into(),
            pr.now_iso().into(),
        ],
    )
    .await?
    .ok_or_else(|| PrError::internal("upsert returned nothing"))?;
    let id = txt(&row["id"]);
    if let Some(a) = article {
        exec(
            &pr.db,
            "insert into pr_articles (journalist_id, company_id, url, title, published_at, source, found_at) values ($1,$2,$3,$4,$5::timestamptz,$6,$7::timestamptz) on conflict do nothing",
            &[
                id.clone().into(),
                company.into(),
                slice16(a.url, 600).into(),
                slice16(a.title, 300).into(),
                A::O(a.published_at),
                slice16(a.source, 120).into(),
                pr.now_iso().into(),
            ],
        )
        .await?;
    }
    Ok(id)
}

/// Search by topic: recent articles → bylines → journalists. Returns (status, journalists).
pub async fn search_journalists(
    pr: &Pr,
    company: &str,
    user: &str,
    topic: &str,
) -> R<(&'static str, Vec<Value>)> {
    find_journalists(pr, company, user, topic, false).await
}

/// `more`: the next articles on this topic, the ones already read left out. Same price as the first search.
pub async fn find_journalists(
    pr: &Pr,
    company: &str,
    user: &str,
    topic: &str,
    more: bool,
) -> R<(&'static str, Vec<Value>)> {
    static NL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\r\n]+").expect("re"));
    let t = slice16(NL.replace_all(topic, " ").trim(), 80);
    if super::util::len16(&t) < 3 {
        return Err(PrError::new(400, "Type a topic, e.g. contract management"));
    }
    let hold = pr
        .reserve(
            company,
            user,
            "pr.find_journalists",
            &format!("jsearch:{}", t.to_lowercase()),
        )
        .await?;
    let mut spend = Spend::default();
    let limit = if more { 45 } else { 15 };
    let Some(news) = search_news(pr, company, &t, &mut spend, limit).await else {
        pr.refund(&hold).await?;
        return Ok(("failed", vec![]));
    };
    let seen: Vec<String> = if more {
        rows(
            &pr.db,
            "select url from pr_articles where company_id = $1",
            &[company.into()],
        )
        .await?
        .iter()
        .map(|r| txt(&r["url"]))
        .collect()
    } else {
        vec![]
    };
    let mut found = vec![];
    let mut reads = 0;
    for r in news
        .iter()
        .filter(|r| !seen.contains(&slice16(&r.url, 600)))
        .take(15)
    {
        let mut author = r.author.clone();
        if author.is_empty() && reads < MAX_BYLINE_READS {
            reads += 1;
            author = read_page(pr, company, &r.url, &mut spend)
                .await
                .map(|p| p.author)
                .unwrap_or_default();
        }
        if !author.is_empty() {
            found.push((r, author));
        }
    }
    pr.settle(&hold, spend.usd).await?;
    let erased: Vec<String> = rows(
        &pr.db,
        "select value from pr_dont_pitch where company_id = $1 and kind = 'hash'",
        &[company.into()],
    )
    .await?
    .iter()
    .map(|x| txt(&x["value"]))
    .collect();
    let mut ids: Vec<String> = vec![];
    for (row, author) in found {
        if erased.contains(&sha(&format!("{author}|{}", row.domain))) {
            continue;
        }
        let id = upsert_journalist(
            pr,
            company,
            NewJournalist {
                name: &author,
                outlet: if row.outlet.is_empty() {
                    &row.domain
                } else {
                    &row.outlet
                },
                outlet_domain: &row.domain,
                beat: &t,
                kind: "journalist",
                source: &format!("Byline on {}", row.url),
            },
            Some(NewArticle {
                url: &row.url,
                title: &row.title,
                published_at: row.published_at.clone(),
                source: &format!("News search \"{t}\""),
            }),
        )
        .await?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let js = if ids.is_empty() {
        vec![]
    } else {
        rows(
            &pr.db,
            "select * from pr_journalists where id = any($1)",
            &[A::V(ids)],
        )
        .await?
    };
    Ok(("done", to_rows(pr, company, &js).await?))
}

pub async fn list_journalists(
    pr: &Pr,
    company: &str,
    list_id: Option<&str>,
    q: &str,
) -> R<Vec<Value>> {
    let js = match list_id.filter(|x| !x.is_empty()) {
        Some(l) => rows(
            &pr.db,
            "select j.* from pr_journalists j join pr_list_members m on m.journalist_id = j.id join pr_lists l on l.id = m.list_id where l.company_id = $1 and l.id = $2 and j.company_id = $1 order by m.added_at",
            &[company.into(), l.into()],
        )
        .await?,
        None => rows(
            &pr.db,
            "select * from pr_journalists where company_id = $1 and ($2 = '' or name ilike $3 or outlet ilike $3 or beat ilike $3) order by found_at desc limit 2000",
            &[company.into(), q.into(), format!("%{q}%").into()],
        )
        .await?,
    };
    to_rows(pr, company, &js).await
}

pub async fn get_journalist(pr: &Pr, company: &str, id: &str) -> R<Value> {
    let Some(r) = one(
        &pr.db,
        "select * from pr_journalists where id = $1 and company_id = $2",
        &[id.into(), company.into()],
    )
    .await?
    else {
        return Err(PrError::new(404, "Not found"));
    };
    let mut row = to_rows(pr, company, &[r]).await?.remove(0);
    let ps = rows(
        &pr.db,
        "select m.pitch_id, p.title, m.state, m.sent_at, m.replied_at from pr_pitch_msgs m join pr_pitches p on p.id = m.pitch_id where m.company_id = $1 and m.journalist_id = $2 order by m.created_at desc",
        &[company.into(), id.into()],
    )
    .await?;
    row["pitches"] = json!(ps
        .iter()
        .map(|p| json!({ "pitchId": p["pitch_id"], "title": p["title"], "state": p["state"], "sentAt": iso_of(&p["sent_at"]), "repliedAt": iso_of(&p["replied_at"]) }))
        .collect::<Vec<_>>());
    Ok(row)
}

pub async fn update_journalist(pr: &Pr, company: &str, id: &str, patch: &Value) -> R<Value> {
    let Some(cur) = one(
        &pr.db,
        "select * from pr_journalists where id = $1 and company_id = $2",
        &[id.into(), company.into()],
    )
    .await?
    else {
        return Err(PrError::new(404, "Not found"));
    };
    if let Some(n) = patch["notes"].as_str() {
        exec(
            &pr.db,
            "update pr_journalists set notes = $3 where id = $1 and company_id = $2",
            &[id.into(), company.into(), slice16(n, 4000).into()],
        )
        .await?;
    }
    if let Some(on) = patch["dontPitch"].as_bool() {
        exec(
            &pr.db,
            "update pr_journalists set dont_pitch = $3 where id = $1 and company_id = $2",
            &[id.into(), company.into(), on.into()],
        )
        .await?;
        if let Some(e) = cur["email"].as_str().filter(|e| !e.is_empty()) {
            let e = e.to_lowercase();
            if on {
                exec(&pr.db, "insert into pr_dont_pitch (company_id, value, kind, reason) values ($1,$2,'email','Marked on the profile') on conflict do nothing", &[company.into(), e.into()]).await?;
            } else {
                exec(&pr.db, "delete from pr_dont_pitch where company_id = $1 and value = $2 and kind = 'email'", &[company.into(), e.into()]).await?;
            }
        }
    }
    get_journalist(pr, company, id).await
}

/// Find and verify their email: about 2 cents, refunded when nothing usable comes back.
pub async fn find_journalist_email(pr: &Pr, company: &str, user: &str, id: &str) -> R<Value> {
    let Some(j) = one(
        &pr.db,
        "select * from pr_journalists where id = $1 and company_id = $2",
        &[id.into(), company.into()],
    )
    .await?
    else {
        return Err(PrError::new(404, "Not found"));
    };
    if super::util::truthy(&j["email"]) && j["email_status"] != "missing" {
        return Ok(to_rows(pr, company, &[j]).await?.remove(0));
    }
    let domain = txt(&j["outlet_domain"]);
    if domain.is_empty() {
        return Err(PrError::new(
            409,
            "We need their outlet's website to look for an email",
        ));
    }
    let hold = pr
        .reserve(company, user, "pr.journalist_email", &format!("email:{id}"))
        .await?;
    let mut spend = Spend::default();
    let hit = find_email(pr, company, &txt(&j["name"]), &domain, &mut spend).await;
    let erased = match &hit {
        Some((e, _)) => one(
            &pr.db,
            "select 1 as x from pr_dont_pitch where company_id = $1 and value = $2",
            &[company.into(), sha(e).into()],
        )
        .await?
        .is_some(),
        None => false,
    };
    match hit.filter(|_| !erased) {
        None => {
            pr.refund(&hold).await?;
            exec(&pr.db, "update pr_journalists set email_status = 'missing', email_checked_at = $2::timestamptz where id = $1", &[id.into(), pr.now_iso().into()]).await?;
        }
        Some((email, status)) => {
            pr.settle(&hold, spend.usd).await?;
            exec(
                &pr.db,
                "update pr_journalists set email = $2, email_status = $3, email_source = $4, email_checked_at = $5::timestamptz where id = $1",
                &[
                    id.into(),
                    email.into(),
                    status.into(),
                    format!(
                        "Found from their name and {domain}, {} · {}",
                        if status == "verified" { "verified" } else { "the server accepts all mail" },
                        pr.today()
                    )
                    .into(),
                    pr.now_iso().into(),
                ],
            )
            .await?;
        }
    }
    let js = rows(
        &pr.db,
        "select * from pr_journalists where id = $1",
        &[id.into()],
    )
    .await?;
    Ok(to_rows(pr, company, &js).await?.remove(0))
}

/// GDPR: delete a journalist's data on request; hashes stay on Don't pitch so they're never found or emailed again.
pub async fn erase_journalist(pr: &Pr, company: &str, id: &str) -> R<Value> {
    let mut tx = pr.db.begin().await?;
    let Some(j) = one(
        &mut *tx,
        "select * from pr_journalists where id = $1 and company_id = $2 for update",
        &[id.into(), company.into()],
    )
    .await?
    else {
        return Err(PrError::new(404, "Not found"));
    };
    let email = j["email"]
        .as_str()
        .filter(|e| !e.is_empty())
        .map(str::to_owned);
    let mut hashes = vec![sha(&format!(
        "{}|{}",
        txt(&j["name"]),
        txt(&j["outlet_domain"])
    ))];
    if let Some(e) = &email {
        hashes.push(sha(e));
    }
    for h in hashes {
        exec(&mut *tx, "insert into pr_dont_pitch (company_id, value, kind, reason) values ($1,$2,'hash','Erased on request') on conflict do nothing", &[company.into(), h.into()]).await?;
    }
    if let Some(e) = &email {
        exec(
            &mut *tx,
            "delete from pr_dont_pitch where company_id = $1 and value = $2",
            &[company.into(), e.to_lowercase().into()],
        )
        .await?;
    }
    let c = || -> Vec<A> { vec![company.into(), id.into()] };
    exec(&mut *tx, "update pr_pitch_msgs set to_email = null, to_name = 'Erased on request', opening = '', follow_text = null where company_id = $1 and journalist_id = $2", &c()).await?;
    exec(
        &mut *tx,
        "update pr_coverage set author = '' where company_id = $1 and lower(author) = lower($2)",
        &[company.into(), txt(&j["name"]).into()],
    )
    .await?;
    exec(
        &mut *tx,
        "update pr_podcasts set host_id = null where company_id = $1 and host_id = $2",
        &c(),
    )
    .await?;
    exec(&mut *tx, "update pr_best_lists set author = '', author_id = null where company_id = $1 and author_id = $2", &c()).await?;
    exec(
        &mut *tx,
        "delete from pr_journalists where id = $2 and company_id = $1",
        &c(),
    )
    .await?;
    tx.commit().await?;
    Ok(json!({ "erased": true }))
}

// ---- lists ----------------------------------------------------------------------------------------------------------

pub async fn lists(pr: &Pr, company: &str) -> R<Vec<Value>> {
    Ok(rows(
        &pr.db,
        "select l.*, (select count(*)::int from pr_list_members m where m.list_id = l.id) as n from pr_lists l where company_id = $1 order by created_at",
        &[company.into()],
    )
    .await?
    .iter()
    .map(|l| json!({ "id": l["id"], "name": l["name"], "notes": l["notes"], "count": l["n"] }))
    .collect())
}
pub async fn add_to_list(
    pr: &Pr,
    company: &str,
    list_id: Option<&str>,
    name: &str,
    ids: &[String],
) -> R<String> {
    let id = match list_id.filter(|x| !x.is_empty()) {
        Some(id) => {
            if one(
                &pr.db,
                "select 1 as x from pr_lists where id = $1 and company_id = $2",
                &[id.into(), company.into()],
            )
            .await?
            .is_none()
            {
                return Err(PrError::new(404, "List not found"));
            }
            id.to_owned()
        }
        None => {
            let id = rid("pl", pr.now_ms());
            let n = name.trim();
            exec(
                &pr.db,
                "insert into pr_lists (id, company_id, name) values ($1,$2,$3)",
                &[
                    id.clone().into(),
                    company.into(),
                    slice16(if n.is_empty() { "New list" } else { n }, 80).into(),
                ],
            )
            .await?;
            id
        }
    };
    let mine = rows(
        &pr.db,
        "select id from pr_journalists where company_id = $1 and id = any($2)",
        &[company.into(), A::V(ids.to_vec())],
    )
    .await?;
    for j in mine {
        exec(&pr.db, "insert into pr_list_members (list_id, journalist_id) values ($1,$2) on conflict do nothing", &[id.clone().into(), txt(&j["id"]).into()]).await?;
    }
    Ok(id)
}
pub async fn remove_from_list(pr: &Pr, company: &str, list_id: &str, jid: &str) -> R<()> {
    exec(
        &pr.db,
        "delete from pr_list_members m using pr_lists l where l.id = m.list_id and l.company_id = $1 and m.list_id = $2 and m.journalist_id = $3",
        &[company.into(), list_id.into(), jid.into()],
    )
    .await?;
    Ok(())
}
pub async fn set_list_notes(pr: &Pr, company: &str, list_id: &str, notes: &str) -> R<()> {
    exec(
        &pr.db,
        "update pr_lists set notes = $3 where id = $1 and company_id = $2",
        &[list_id.into(), company.into(), slice16(notes, 4000).into()],
    )
    .await?;
    Ok(())
}

// ---- Don't pitch ----------------------------------------------------------------------------------------------------

pub async fn dont_pitch_list(pr: &Pr, company: &str) -> R<Vec<Value>> {
    Ok(rows(
        &pr.db,
        "select value, kind, reason, added_at from pr_dont_pitch where company_id = $1 and kind <> 'hash' order by added_at desc",
        &[company.into()],
    )
    .await?
    .iter()
    .map(|r| json!({ "value": r["value"], "kind": r["kind"], "reason": r["reason"], "at": iso_of(&r["added_at"]) }))
    .collect())
}
pub async fn add_dont_pitch(pr: &Pr, company: &str, raw: &str, reason: &str) -> R<()> {
    static EMAIL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[^\s@]+@[^\s@]+\.[a-z]{2,}$").expect("re"));
    static DOMAIN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-z0-9-]+(\.[a-z0-9-]+)+$").expect("re"));
    let low = raw.trim().to_lowercase();
    let v = low.strip_prefix('@').unwrap_or(&low).to_owned();
    if !EMAIL.is_match(&v) && !DOMAIN.is_match(&v) {
        return Err(PrError::new(400, "Use an email or a domain"));
    }
    let kind = if v.contains('@') { "email" } else { "domain" };
    exec(
        &pr.db,
        "insert into pr_dont_pitch (company_id, value, kind, reason) values ($1,$2,$3,$4) on conflict do nothing",
        &[company.into(), v.clone().into(), kind.into(), reason.into()],
    )
    .await?;
    if v.contains('@') {
        exec(&pr.db, "update pr_journalists set dont_pitch = true where company_id = $1 and lower(email) = $2", &[company.into(), v.into()]).await?;
    }
    Ok(())
}
pub async fn remove_dont_pitch(pr: &Pr, company: &str, v: &str) -> R<()> {
    let v = v.trim().to_lowercase();
    exec(
        &pr.db,
        "delete from pr_dont_pitch where company_id = $1 and value = $2 and kind <> 'hash'",
        &[company.into(), v.clone().into()],
    )
    .await?;
    exec(
        &pr.db,
        "update pr_journalists set dont_pitch = false where company_id = $1 and lower(email) = $2",
        &[company.into(), v.into()],
    )
    .await?;
    Ok(())
}
