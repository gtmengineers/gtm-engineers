//! What arrives at the press desk (Node `pipeline/pr/inbox.ts`). Every message is stored once (by the mail service's
//! id); only mail from a known digest sender is scanned. A scan splits the digest into requests and scores fit with a
//! judgment (never our writing AI). One digest costs `pr.request_scan` (held, settled at real cost, refunded on failure).

use super::digests::{Parsed, html_to_text, links_of, parse_digest, source_of};
use super::mail::Inbound;
use super::settings::{Profile, get_settings, num, profile_for};
use super::util::{hex_id, iso_ms, iso_of, js_round, ms_of, slice16, txt};
use super::{A, Pr, R, exec, one, rows};
use gtm_ai::judgments::{Context, JudgeResult, judge_request, mock_judge, parse_judge};
use serde_json::{Value, json};

/// Apply one verified webhook event. Returns what happened (for logs and tests).
pub async fn handle_inbound(pr: &Pr, e: &Inbound) -> R<&'static str> {
    let inbox = match e {
        Inbound::Message { inbox_id, .. } | Inbound::Status { inbox_id, .. } => inbox_id,
    };
    let Some(desk) = one(
        &pr.db,
        "select company_id from pr_inboxes where inbox_id = $1",
        &[inbox.into()],
    )
    .await?
    else {
        return Ok("unknown_inbox");
    };
    let company = txt(&desk["company_id"]);
    let Inbound::Message {
        id,
        from,
        subject,
        text,
        html,
        received_at,
        ..
    } = e
    else {
        let Inbound::Status {
            suspended, reason, ..
        } = e
        else {
            unreachable!()
        };
        super::mail::set_suspended(
            pr,
            inbox,
            suspended.then_some(if reason.is_empty() { "other" } else { reason }),
        )
        .await?;
        return Ok(if *suspended {
            "suspended"
        } else {
            "reactivated"
        });
    };
    let source = source_of(from);
    let body = if !text.trim().is_empty() {
        text.clone()
    } else if let Some(h) = html {
        html_to_text(h)
    } else {
        String::new()
    };
    let received = ms_of(&json!(received_at))
        .map_or_else(|| iso_ms(chrono::Utc::now().timestamp_millis()), iso_ms);
    let row = one(
        &pr.db,
        r#"insert into pr_messages (id, company_id, provider_id, "from", subject, received_at, text, html, digest_source, parsed)
           values ($1, $2, $3, $4, $5, $6::timestamptz, $7, $8, $9, $10) on conflict (provider_id) do nothing returning id"#,
        &[
            hex_id("pm", 10).into(),
            company.clone().into(),
            id.into(),
            slice16(from, 300).into(),
            slice16(subject, 500).into(),
            received.into(),
            slice16(&body, 400_000).into(),
            A::O(html.as_ref().map(|h| slice16(h, 800_000))),
            A::O(source.map(str::to_owned)),
            (source.is_none()).into(),
        ],
    )
    .await?;
    let Some(row) = row else {
        return Ok("duplicate");
    };
    if source.is_none() {
        // Not a digest: only ever used to mark a pitch replied. Never parsed into requests, never charged.
        if let Err(err) = super::pitches::match_reply(pr, &company, e).await {
            eprintln!("pr reply match: {}", err.message);
        }
        return Ok("ignored");
    }
    let mid = txt(&row["id"]);
    pr.enqueue(
        "pr_scan",
        json!({ "id": mid }),
        Some(format!("pr_scan:{mid}")),
    )
    .await?;
    Ok("stored")
}

/// A judgment (Jev through the data gateway; the stand-in under PROVIDER_MODE=mock), as Node's `judge`.
pub async fn judge(
    pr: &Pr,
    question: &str,
    ctx: &Context,
    above: f64,
    below: f64,
    company: &str,
) -> Result<JudgeResult, String> {
    if pr.mock {
        return Ok(mock_judge(question, ctx, above, below));
    }
    let req = judge_request(question, ctx, company);
    let o = gtm_providers::CallOptions::new(&req.workspace_id, &req.idempotency_key);
    let mut attempts = gtm_providers::Attempts::default();
    let r = pr
        .providers
        .call(req.endpoint, &req.body, &o, &mut attempts, pr.now_ms())
        .await
        .map_err(|e| e.0)?;
    parse_judge(r.status, &r.body, r.cost_usd, above, below).map_err(|e| e.message)
}

pub struct Scan {
    pub status: &'static str,
    pub found: usize,
}

/// Split one stored digest into requests and score each. Safe to call twice: a parsed message is left alone.
pub async fn scan_message(pr: &Pr, message_id: &str) -> R<Scan> {
    let key = format!("pr_scan:{message_id}");
    let Some(held) = gtm_db::lock::SessionLock::try_take(&pr.db, key).await? else {
        return Ok(Scan {
            status: "busy",
            found: 0,
        });
    };
    let r = scan_locked(pr, message_id).await;
    held.release().await;
    r
}

async fn scan_locked(pr: &Pr, message_id: &str) -> R<Scan> {
    let Some(m) = one(
        &pr.db,
        "select id, company_id, digest_source, text, received_at, parsed from pr_messages where id = $1",
        &[message_id.into()],
    )
    .await?
    else {
        return Ok(Scan { status: "skipped", found: 0 });
    };
    let source = txt(&m["digest_source"]);
    if m["parsed"] == true || source.is_empty() {
        return Ok(Scan {
            status: "skipped",
            found: 0,
        });
    }
    let company = txt(&m["company_id"]);
    let settings = get_settings(pr, &company).await?;
    if settings["sources"][&source] != true && !super::util::truthy(&settings["sources"][&source]) {
        exec(
            &pr.db,
            "update pr_messages set parsed = true, scan_error = 'source off' where id = $1",
            &[message_id.into()],
        )
        .await?;
        return Ok(Scan {
            status: "skipped",
            found: 0,
        });
    }
    let received = ms_of(&m["received_at"]).unwrap_or_else(|| pr.now_ms());
    let found = parse_digest(Some(&source), &txt(&m["text"]), received);
    if found.is_empty() {
        exec(
            &pr.db,
            "update pr_messages set parsed = true, requests_found = 0, scan_error = null where id = $1",
            &[message_id.into()],
        )
        .await?;
        return Ok(Scan {
            status: "nothing",
            found: 0,
        });
    }
    let hold = pr
        .reserve(
            &company,
            super::SYSTEM_USER,
            "pr.request_scan",
            &format!("scan:{message_id}"),
        )
        .await?;
    let run = async {
        let profile = profile_for(pr, &company).await?;
        let (mut usd, mut n) = (0., 0);
        for p in &found {
            let open = p
                .deadline
                .as_deref()
                .and_then(super::util::parse_date)
                .is_none_or(|d| d > pr.now_ms());
            let ins = one(
                &pr.db,
                "insert into pr_requests (id, company_id, message_id, source, outlet, journalist_name, reply_to, topic, wants, criteria, format, deadline, status)
                 values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10::jsonb,$11,$12::timestamptz,$13) on conflict (message_id, reply_to, topic) do nothing returning id",
                &[
                    hex_id("pr", 10).into(),
                    company.clone().into(),
                    message_id.into(),
                    source.clone().into(),
                    p.outlet.clone().into(),
                    p.journalist.clone().into(),
                    p.reply_to.clone().into(),
                    p.topic.clone().into(),
                    p.wants.clone().into(),
                    A::J(json!(p.criteria)),
                    p.format.clone().into(),
                    A::O(p.deadline.clone()),
                    (if open { "open" } else { "expired" }).into(),
                ],
            )
            .await?;
            let Some(ins) = ins else { continue };
            n += 1;
            if !open {
                continue;
            }
            let fit = score_fit(pr, &company, p, &profile)
                .await
                .map_err(super::PrError::internal)?;
            usd += fit.2;
            exec(
                &pr.db,
                "update pr_requests set fit_score = $2, fit_reasons = $3::jsonb, hidden = $4 where id = $1",
                &[
                    txt(&ins["id"]).into(),
                    A::I(fit.0),
                    A::J(fit.1),
                    ((fit.0 as f64) < num(&settings, "minFit")).into(),
                ],
            )
            .await?;
        }
        pr.settle(&hold, usd).await?;
        exec(
            &pr.db,
            "update pr_messages set parsed = true, requests_found = $2, scan_error = null where id = $1",
            &[message_id.into(), A::I(n)],
        )
        .await?;
        Ok::<_, super::PrError>(n as usize)
    };
    match run.await {
        Ok(n) => Ok(Scan {
            status: "done",
            found: n,
        }),
        Err(e) => {
            eprintln!("pr scan failed {message_id}: {}", e.message);
            let _ = pr.refund(&hold).await;
            exec(
                &pr.db,
                "update pr_messages set scan_error = 'failed' where id = $1",
                &[message_id.into()],
            )
            .await?;
            Ok(Scan {
                status: "failed",
                found: 0,
            })
        }
    }
}

/// The worker's hourly sweep: digests that couldn't be scanned in the last 3 days.
pub async fn rescan(pr: &Pr, limit: i64) -> R<usize> {
    let since = iso_ms(pr.now_ms() - 3 * 86_400_000);
    let ids = rows(
        &pr.db,
        "select id from pr_messages where not parsed and digest_source is not null and received_at > $2::timestamptz order by received_at limit $1",
        &[A::I(limit), since.into()],
    )
    .await?;
    for r in &ids {
        let _ = scan_message(pr, &txt(&r["id"])).await;
    }
    Ok(ids.len())
}

/// Fit 0–100: does the company's field match the ask (one judgment), times how many of the journalist's criteria the
/// company or its spokesperson meets (one judgment each, up to five). Returns (score, reasons, cost).
pub async fn score_fit(
    pr: &Pr,
    company: &str,
    p: &Parsed,
    profile: &Profile,
) -> Result<(i64, Value, f64), String> {
    let sp = &profile.spokesperson;
    let facts: Context = vec![
        ("company".into(), json!(profile.company)),
        ("website".into(), json!(profile.site)),
        ("offerings".into(), json!(profile.offerings)),
        ("buyers".into(), json!(profile.buyers)),
        ("seller_type".into(), json!(profile.seller_type)),
        ("company_facts".into(), json!(profile.facts)),
        (
            "customer_results".into(),
            json!(
                profile
                    .proof
                    .iter()
                    .take(10)
                    .map(|x| x.fact.clone())
                    .collect::<Vec<_>>()
            ),
        ),
        ("pr_topics".into(), json!(profile.topics)),
        (
            "spokesperson".into(),
            json!(
                [sp.name.clone(), sp.title.clone()]
                    .into_iter()
                    .filter(|x| !x.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ),
        ("spokesperson_bio".into(), json!(sp.bio)),
        ("journalist_topic".into(), json!(p.topic)),
        ("journalist_request".into(), json!(p.wants)),
        ("outlet".into(), json!(p.outlet)),
    ];
    let mut usd = 0.;
    let t = judge(pr, "Could this company's spokesperson give the journalist a useful, expert answer to this request, from the company's own field and experience (not a stretch, not a product pitch)?", &facts, 0.6, 0.35, company).await?;
    usd += t.cost_usd;
    let (mut qualifies, mut missing, mut unsure) = (vec![], vec![], vec![]);
    let mut factor = 1.;
    for c in p.criteria.iter().take(5) {
        let mut ctx = facts.clone();
        ctx.push(("requirement".into(), json!(c)));
        let j = judge(pr, &format!("The journalist wants sources who meet this requirement: \"{c}\". Does the company or its spokesperson meet it? A requirement that excludes someone (e.g. \"no vendors\") is met only if the company is not what it excludes."), &ctx, 0.6, 0.35, company).await?;
        usd += j.cost_usd;
        let short = if super::util::len16(c) > 60 {
            static TAIL: std::sync::LazyLock<regex::Regex> =
                std::sync::LazyLock::new(|| regex::Regex::new(r"\s+\S*$").expect("re"));
            format!("{}…", TAIL.replace(&slice16(c, 58), ""))
        } else {
            c.clone()
        };
        match j.verdict.as_str() {
            "keep" => qualifies.push(short),
            "drop" => {
                missing.push(short);
                factor *= 0.35;
            }
            _ => {
                unsure.push(short);
                factor *= 0.8;
            }
        }
    }
    let score = js_round(t.probability * factor * 100.).clamp(0., 100.) as i64;
    let topic = match t.verdict.as_str() {
        "keep" => "In your field",
        "drop" => "Outside your field",
        _ => "Partly your field",
    };
    let parts: Vec<String> = [
        (!qualifies.is_empty()).then(|| format!("You qualify: {}", qualifies.join(", "))),
        (!missing.is_empty()).then(|| format!("Missing: {}", missing.join(", "))),
        (!unsure.is_empty()).then(|| format!("Check: {}", unsure.join(", "))),
    ]
    .into_iter()
    .flatten()
    .collect();
    let line = if parts.is_empty() {
        topic.to_owned()
    } else {
        parts.join(" · ")
    };
    Ok((
        score,
        json!({ "qualifies": qualifies, "missing": missing, "unsure": unsure, "topic": topic, "line": line }),
        usd,
    ))
}

// ---- reading for the screens ----------------------------------------------------------------------------------------

pub const VIEWS: [&str; 5] = ["fit", "open", "hidden", "sent", "skipped"];

/// One company's requests. Requests whose deadline passed are closed first. fit = open and above the bar.
pub async fn list_requests(pr: &Pr, company: &str, view: &str) -> R<Vec<Value>> {
    exec(
        &pr.db,
        "update pr_requests set status = 'expired' where company_id = $1 and status in ('open', 'drafted') and deadline is not null and deadline < $2::timestamptz",
        &[company.into(), pr.now_iso().into()],
    )
    .await?;
    let w = match view {
        "open" => "status in ('open','drafted','sending')",
        "hidden" => "status in ('open','drafted') and hidden",
        "sent" => "status = 'sent'",
        "skipped" => "status = 'skipped'",
        _ => "status in ('open','drafted','sending') and not hidden",
    };
    let order = if view == "sent" {
        "sent_at desc"
    } else {
        "fit_score desc nulls last, deadline asc nulls last"
    };
    Ok(rows(
        &pr.db,
        &format!(
            "select * from pr_requests where company_id = $1 and {w} order by {order} limit 200"
        ),
        &[company.into()],
    )
    .await?
    .iter()
    .map(to_row)
    .collect())
}

pub fn to_row(r: &Value) -> Value {
    let mut o = json!({
        "id": r["id"], "source": r["source"], "outlet": r["outlet"], "journalist": r["journalist_name"], "topic": r["topic"],
        "wants": r["wants"], "criteria": if r["criteria"].is_null() { json!([]) } else { r["criteria"].clone() }, "format": r["format"],
        "deadline": iso_of(&r["deadline"]), "fit": r["fit_score"],
        "reasons": if super::util::truthy(&r["fit_reasons"]["line"]) { r["fit_reasons"].clone() } else { Value::Null },
        "hidden": r["hidden"], "status": r["status"], "draftState": r["draft_state"], "draftError": r["draft_error"], "answer": r["answer"],
        "flags": if r["answer_flags"].is_null() { json!([]) } else { r["answer_flags"].clone() },
        "sentAt": iso_of(&r["sent_at"]), "canReply": super::util::truthy(&r["reply_to"]),
    });
    if r["facts"].is_array() {
        o["facts"] = r["facts"].clone();
    }
    o
}

pub async fn counts(pr: &Pr, company: &str) -> R<Value> {
    Ok(one(
        &pr.db,
        "select count(*) filter (where status in ('open','drafted','sending') and not hidden)::int as fit,
            count(*) filter (where status in ('open','drafted') and hidden)::int as hidden, count(*) filter (where status = 'sent')::int as sent,
            count(*) filter (where status = 'skipped')::int as skipped from pr_requests where company_id = $1",
        &[company.into()],
    )
    .await?
    // In the query's order, as the app answers (to_jsonb sorts keys its own way).
    .map(|r| json!({ "fit": r["fit"], "hidden": r["hidden"], "sent": r["sent"], "skipped": r["skipped"] }))
    .unwrap_or(json!({ "fit": 0, "hidden": 0, "sent": 0, "skipped": 0 })))
}

/// Mail from a known source that held no requests (sign-up confirmations): subject and its links, newest first.
pub async fn desk_mail(pr: &Pr, company: &str) -> R<Vec<Value>> {
    Ok(rows(
        &pr.db,
        "select subject, digest_source, received_at, text from pr_messages where company_id = $1 and digest_source is not null and parsed and requests_found = 0 and scan_error is null order by received_at desc limit 5",
        &[company.into()],
    )
    .await?
    .iter()
    .map(|r| json!({ "source": r["digest_source"], "subject": r["subject"], "at": iso_of(&r["received_at"]), "links": links_of(&txt(&r["text"])) }))
    .collect())
}
