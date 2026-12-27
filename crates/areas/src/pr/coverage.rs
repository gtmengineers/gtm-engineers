//! Coverage, weekly (Node `pipeline/pr/coverage.ts`): mentions of the company in the news, each tied to the pitch that
//! won it; whether the article links to the company's site; how often AI answers named or cited the company in Search's
//! latest weekly AI check. "Share it" drafts a LinkedIn post and a Newsletter item onto the Board.

use super::data::{NewsRow, Spend, company_news, host_of, read_page, search_news};
use super::settings::profile_for;
use super::util::{hex_id, iso_ms, iso_of, ms_of, rid, slice16, txt};
use super::{A, Pr, PrError, R, SYSTEM_USER, exec, one, rows};
use chrono::{Datelike, TimeZone};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

const MAX_LINK_READS: usize = 5;

/// The Monday of this UTC week, "YYYY-MM-DD".
pub fn iso_week(now: i64) -> String {
    let d = chrono::Utc
        .timestamp_millis_opt(now)
        .single()
        .unwrap_or_default();
    let back = i64::from(d.weekday().num_days_from_monday());
    iso_ms(now - back * 86_400_000)[..10].to_owned()
}

/// Returns (status, found): done | week | no_brand | failed.
pub async fn scan_coverage(pr: &Pr, company: &str, user: &str) -> R<(&'static str, usize)> {
    let p = profile_for(pr, company).await?;
    let brand = p.company.trim().to_owned();
    let domain = host_of(&p.site);
    if brand.is_empty() && domain.is_empty() {
        return Ok(("no_brand", 0));
    }
    let week = iso_week(pr.now_ms());
    let done = one(
        &pr.db,
        "select 1 as x from ledger where company_id::text = $1 and action_key = 'pr.coverage_scan' and ref = $2 and status <> 'refunded' limit 1",
        &[company.into(), format!("coverage:{week}").into()],
    )
    .await
    .ok()
    .flatten()
    .is_some();
    if done {
        return Ok(("week", 0));
    }
    let hold = pr
        .reserve(
            company,
            user,
            "pr.coverage_scan",
            &format!("coverage:{week}"),
        )
        .await?;
    let mut spend = Spend::default();
    let news = if brand.is_empty() {
        Some(vec![])
    } else {
        search_news(pr, company, &format!("\"{brand}\""), &mut spend, 20).await
    };
    let cnews = if domain.is_empty() {
        vec![]
    } else {
        company_news(pr, company, &domain, &mut spend).await
    };
    if news.is_none() && cnews.is_empty() {
        pr.refund(&hold).await?;
        return Ok(("failed", 0));
    }
    let lower = brand.to_lowercase();
    let mut found_rows: Vec<(NewsRow, &str)> = vec![];
    for r in news.unwrap_or_default() {
        if r.domain != domain
            && !r.domain.ends_with(&format!(".{domain}"))
            && format!("{} {}", r.title, r.snippet)
                .to_lowercase()
                .contains(&lower)
        {
            found_rows.push((r, "news"));
        }
    }
    for r in cnews {
        if r.domain != domain && !found_rows.iter().any(|x| x.0.url == r.url) {
            found_rows.push((r, "company_news"));
        }
    }
    let (mut reads, mut found) = (0, 0);
    for (r, source) in found_rows.iter().take(30) {
        let ins = one(
            &pr.db,
            "insert into pr_coverage (id, company_id, url, title, outlet, outlet_domain, author, published_at, snippet, source) values ($1,$2,$3,$4,$5,$6,$7,$8::timestamptz,$9,$10)
             on conflict (company_id, url) do nothing returning id",
            &[
                rid("cv", pr.now_ms()).into(),
                company.into(),
                r.url.clone().into(),
                r.title.clone().into(),
                r.outlet.clone().into(),
                r.domain.clone().into(),
                r.author.clone().into(),
                A::O(r.published_at.clone()),
                r.snippet.clone().into(),
                (*source).into(),
            ],
        )
        .await?;
        let Some(ins) = ins else { continue };
        let cid = txt(&ins["id"]);
        found += 1;
        if reads < MAX_LINK_READS && !domain.is_empty() {
            reads += 1;
            if let Some(page) = read_page(pr, company, &r.url, &mut spend).await {
                let links = page.links.iter().any(|l| {
                    let h = host_of(l);
                    h == domain || h.ends_with(&format!(".{domain}"))
                });
                exec(
                    &pr.db,
                    "update pr_coverage set links_to_you = $2, author = case when author = '' then $3 else author end where id = $1",
                    &[cid.clone().into(), links.into(), page.author.into()],
                )
                .await?;
            }
        }
        match_to_pitch(pr, company, &cid).await?;
    }
    pr.settle(&hold, spend.usd).await?;
    Ok(("done", found))
}

/// The pitch that won it: one sent to that outlet or to the article's author in the 90 days before it ran (the latest).
/// A request answered to that outlet counts too.
pub async fn match_to_pitch(pr: &Pr, company: &str, coverage_id: &str) -> R<Option<String>> {
    let Some(c) = one(
        &pr.db,
        "select * from pr_coverage where id = $1 and company_id = $2",
        &[coverage_id.into(), company.into()],
    )
    .await?
    else {
        return Ok(None);
    };
    let at_ms = ms_of(&c["published_at"]).unwrap_or_else(|| pr.now_ms());
    let (at, since) = (iso_ms(at_ms), iso_ms(at_ms - 90 * 86_400_000));
    let m = one(
        &pr.db,
        "select m.id, m.pitch_id from pr_pitch_msgs m left join pr_journalists j on j.id = m.journalist_id
         where m.company_id = $1 and m.sent_at is not null and m.sent_at between $2::timestamptz and $3::timestamptz and ((j.outlet_domain <> '' and (j.outlet_domain = $4 or $4 like '%.' || j.outlet_domain)) or ($5 <> '' and lower(m.to_name) = lower($5)))
         order by m.sent_at desc limit 1",
        &[company.into(), since.clone().into(), at.clone().into(), txt(&c["outlet_domain"]).into(), txt(&c["author"]).into()],
    )
    .await?;
    if let Some(m) = m {
        exec(
            &pr.db,
            "update pr_coverage set pitch_id = $2, msg_id = $3 where id = $1",
            &[
                coverage_id.into(),
                txt(&m["pitch_id"]).into(),
                txt(&m["id"]).into(),
            ],
        )
        .await?;
        return Ok(Some(txt(&m["pitch_id"])));
    }
    let r = one(
        &pr.db,
        "select id from pr_requests where company_id = $1 and status = 'sent' and sent_at between $2::timestamptz and $3::timestamptz and outlet <> '' and lower($4) like '%' || lower(outlet) || '%' order by sent_at desc limit 1",
        &[company.into(), since.into(), at.into(), format!("{} {}", txt(&c["outlet"]), txt(&c["outlet_domain"])).into()],
    )
    .await?;
    if let Some(r) = r {
        exec(
            &pr.db,
            "update pr_coverage set request_id = $2 where id = $1",
            &[coverage_id.into(), txt(&r["id"]).into()],
        )
        .await?;
    }
    Ok(None)
}

pub async fn list_coverage(pr: &Pr, company: &str) -> R<Value> {
    let cs = rows(
        &pr.db,
        "select c.*, p.title as pitch_title from pr_coverage c left join pr_pitches p on p.id = c.pitch_id where c.company_id = $1 order by c.published_at desc nulls last, c.found_at desc limit 200",
        &[company.into()],
    )
    .await?;
    let ai = rows(
        &pr.db,
        "select engine, count(*)::int as runs, count(*) filter (where you_at is not null)::int as named, count(*) filter (where cited)::int as cited, max(week) as week
         from ai_checks where company_id = $1 and week = (select max(week) from ai_checks where company_id = $1) group by engine order by engine",
        &[company.into()],
    )
    .await
    .unwrap_or_default();
    let last = one(
        &pr.db,
        "select max(at) as at from ledger where company_id::text = $1 and action_key = 'pr.coverage_scan' and status <> 'refunded'",
        &[company.into()],
    )
    .await
    .ok()
    .flatten()
    .map_or(Value::Null, |r| iso_of(&r["at"]));
    Ok(json!({
        "coverage": cs.iter().map(|c| json!({ "id": c["id"], "url": c["url"], "title": c["title"], "outlet": c["outlet"], "author": c["author"],
            "publishedAt": iso_of(&c["published_at"]), "snippet": c["snippet"], "linksToYou": c["links_to_you"], "pitchId": c["pitch_id"],
            "pitchTitle": c["pitch_title"], "requestId": c["request_id"], "source": c["source"], "sharedAt": iso_of(&c["shared_at"]) })).collect::<Vec<_>>(),
        "ai": ai.iter().map(|a| json!({ "engine": a["engine"], "runs": a["runs"], "named": a["named"], "cited": a["cited"],
            "week": if a["week"].is_null() { Value::Null } else { json!(slice16(&txt(&a["week"]), 10)) } })).collect::<Vec<_>>(),
        "lastScan": last,
    }))
}

/// Add a mention by hand (a podcast episode, a quote we didn't catch).
pub async fn add_coverage(pr: &Pr, company: &str, url: &str, title: &str) -> R<String> {
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://\S+$").expect("re"));
    if !LINK.is_match(url) {
        return Err(PrError::new(400, "Paste the article's link"));
    }
    let r = one(
        &pr.db,
        "insert into pr_coverage (id, company_id, url, title, outlet, outlet_domain, published_at, source) values ($1,$2,$3,$4,$5,$5,$6::timestamptz,'added')
         on conflict (company_id, url) do update set title = case when excluded.title <> '' then excluded.title else pr_coverage.title end returning id",
        &[rid("cv", pr.now_ms()).into(), company.into(), slice16(url, 600).into(), slice16(title, 300).into(), host_of(url).into(), pr.now_iso().into()],
    )
    .await?
    .unwrap_or(Value::Null);
    let id = txt(&r["id"]);
    match_to_pitch(pr, company, &id).await?;
    Ok(id)
}

/// Share it: a LinkedIn post and a Newsletter item drafted onto the Board (Search's workspace `shares`). Once per article.
pub async fn share_coverage(pr: &Pr, company: &str, id: &str, by: &str) -> R<Value> {
    let Some(c) = one(
        &pr.db,
        "select * from pr_coverage where id = $1 and company_id = $2",
        &[id.into(), company.into()],
    )
    .await?
    else {
        return Err(PrError::new(404, "Not found"));
    };
    let key = format!("pr:{}", txt(&c["id"]));
    let day = pr.today();
    let uid = || hex_id("x", 5)[2..].to_owned();
    let (outlet, title, url) = (txt(&c["outlet"]), txt(&c["title"]), txt(&c["url"]));
    let mut tx = pr.db.begin().await?;
    let row = one(
        &mut *tx,
        "select doc from company_state where company_id = $1 and key = 'search' for update",
        &[company.into()],
    )
    .await?;
    let mut doc = row
        .map(|r| r["doc"].clone())
        .filter(Value::is_object)
        .unwrap_or(json!({}));
    if !doc["shares"].is_array() {
        doc["shares"] = json!([]);
    }
    let added = if doc["shares"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x["pageId"] == key.as_str()))
    {
        false
    } else {
        let shares = doc["shares"].as_array_mut().expect("array");
        shares.push(json!({ "id": uid(), "agent": "Social", "pageId": key, "title": format!("LinkedIn post: {outlet} coverage"), "state": "draft", "at": day,
            "text": format!("{outlet} wrote about us: \"{title}\".\n\nThanks for the conversation.\n\nRead it: {url}") }));
        shares.push(json!({ "id": uid(), "agent": "Email", "pageId": key, "title": format!("Newsletter item: {outlet} coverage"), "state": "draft", "at": day,
            "text": format!("In the news: {outlet}, \"{title}\". Read it: {url}") }));
        exec(
            &mut *tx,
            "insert into company_state (company_id, key, doc, updated_by) values ($1, 'search', $2::jsonb, $3)
             on conflict (company_id, key) do update set doc = excluded.doc, version = company_state.version + 1, updated_at = now(), updated_by = excluded.updated_by",
            &[company.into(), A::J(doc), by.into()],
        )
        .await?;
        true
    };
    tx.commit().await?;
    exec(
        &pr.db,
        "update pr_coverage set shared_at = coalesce(shared_at, $2::timestamptz) where id = $1",
        &[id.into(), pr.now_iso().into()],
    )
    .await?;
    Ok(json!({ "shared": added }))
}

pub async fn scan_all(pr: &Pr) -> R<usize> {
    let cos = super::jobs::pr_companies(pr).await?;
    for c in &cos {
        if let Err(e) = scan_coverage(pr, c, SYSTEM_USER).await {
            eprintln!("pr coverage {c}: {}", e.message);
        }
    }
    Ok(cos.len())
}
pub async fn start_coverage(pr: &Pr, company: &str, user: &str) -> R<()> {
    pr.enqueue(
        "pr_coverage",
        json!({ "companyId": company, "userId": user }),
        Some(format!("pr_coverage:{company}:{}", iso_week(pr.now_ms()))),
    )
    .await
}
