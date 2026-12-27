//! Exact, company-scoped warehouse facts used to ground Ask AI.
use super::{Search, s};
use serde_json::{Value, json};
fn nf(v: f64) -> String {
    let t = format!("{:.0}", crate::toolkit::js::round(v));
    let mut out = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i) % 3 == 0 && c != '-' && !out.ends_with('-') {
            out.push(',');
        }
        out.push(c);
    }
    out
}
fn pct(a: f64, b: f64) -> String {
    if b == 0.0 {
        "new".into()
    } else {
        format!(
            "{}{}%",
            if a >= b { "+" } else { "" },
            nf((a - b) / b * 100.0)
        )
    }
}
pub async fn facts(search: &Search, company: &str) -> Result<Vec<Value>, sqlx::Error> {
    let mut out = vec![];
    for (source, key, label) in [
        ("search_console", "search", "Search Console"),
        ("bing_webmaster", "bing", "Bing"),
    ] {
        let status: Option<String> = sqlx::query_scalar(
            "select status from wh.sources where company_id::text=$1 and source=$2 and enabled",
        )
        .bind(company)
        .bind(source)
        .fetch_optional(&search.db)
        .await?;
        let Some(status) = status else {
            out.push(json!({"key":key,"label":label,"connected":false,"lines":[if key=="search"{"Search Console not connected · connect it on Connections to see real clicks and search terms"}else{"Bing Webmaster Tools not connected · add its API key on Connections to see Bing searches"}]}));
            continue;
        };
        let end:Option<chrono::NaiveDate>=sqlx::query_scalar("select max(day) from wh.metrics_daily where company_id::text=$1 and source=$2 and dims_key=''").bind(company).bind(source).fetch_one(&search.db).await?;
        let loading = if key == "search" && status == "loading_history" {
            " (still reading history)"
        } else {
            ""
        };
        let Some(end) = end else {
            out.push(json!({"key":key,"label":label,"connected":true,"lines":[format!("{label}: no data read yet{loading}")]}));
            continue;
        };
        let(c1,c0,i1,i0):(f64,f64,f64,f64)=sqlx::query_as("select coalesce(sum(value) filter(where metric='clicks' and day>$3::date-28),0)::float8,coalesce(sum(value) filter(where metric='clicks' and day>$3::date-56 and day<=$3::date-28),0)::float8,coalesce(sum(value) filter(where metric='impressions' and day>$3::date-28),0)::float8,coalesce(sum(value) filter(where metric='impressions' and day>$3::date-56 and day<=$3::date-28),0)::float8 from wh.metrics_daily where company_id::text=$1 and source=$2 and dims_key='' and day<=$3").bind(company).bind(source).bind(end).fetch_one(&search.db).await?;
        let mut lines = vec![if key == "search" {
            format!(
                "Search Console, 28 days to {end}{loading}: {} clicks ({} vs the 28 days before), {} impressions ({})",
                nf(c1),
                pct(c1, c0),
                nf(i1),
                pct(i1, i0)
            )
        } else {
            format!(
                "Bing, 28 days to {end}: {} clicks ({} vs the 28 days before), {} impressions",
                nf(c1),
                pct(c1, c0),
                nf(i1)
            )
        }];
        if key == "search" {
            let pages:Vec<(String,Option<f64>,Option<f64>)>=sqlx::query_as("select dims->>'page',sum(value) filter(where metric='clicks')::float8,sum(value) filter(where metric='impressions')::float8 from wh.metrics_daily where company_id::text=$1 and source='search_console' and dims?'page' and not dims?'query' and day>$2::date-28 and day<=$2 group by 1 order by 2 desc nulls last limit 30").bind(company).bind(end).fetch_all(&search.db).await?;
            let top: Vec<_> = pages
                .iter()
                .filter(|(_, c, _)| c.unwrap_or(0.0) > 0.0)
                .take(5)
                .map(|(p, c, _)| format!("{p} {}", nf(c.unwrap_or(0.0))))
                .collect();
            if !top.is_empty() {
                lines.push(format!("top pages by clicks: {}", top.join("; ")));
            }
            let low: Vec<_> = pages
                .iter()
                .filter(|(_, c, i)| {
                    i.unwrap_or(0.0) >= 500.0 && c.unwrap_or(0.0) / i.unwrap_or(1.0) < 0.01
                })
                .take(3)
                .map(|(p, c, i)| {
                    format!(
                        "{p} {} impressions, {} clicks",
                        nf(i.unwrap_or(0.0)),
                        nf(c.unwrap_or(0.0))
                    )
                })
                .collect();
            if !low.is_empty() {
                lines.push(format!(
                    "seen but rarely clicked (under 1% click rate): {}",
                    low.join("; ")
                ));
            }
            let qs:Vec<(String,f64)>=sqlx::query_as("select dims->>'query',(coalesce(sum(value) filter(where day>$2::date-28),0)-coalesce(sum(value) filter(where day<=$2::date-28),0))::float8 from wh.metrics_daily where company_id::text=$1 and source='search_console' and metric='clicks' and dims?'query' and day>$2::date-56 and day<=$2 group by 1").bind(company).bind(end).fetch_all(&search.db).await?;
            let (mut up, mut down): (Vec<_>, Vec<_>) = qs.into_iter().partition(|(_, d)| *d > 0.0);
            up.sort_by(|a, b| b.1.total_cmp(&a.1));
            down.retain(|(_, d)| *d < 0.0);
            down.sort_by(|a, b| a.1.total_cmp(&b.1));
            if !up.is_empty() {
                lines.push(format!(
                    "search terms gaining clicks: {}",
                    up.iter()
                        .take(3)
                        .map(|(q, d)| format!("\"{q}\" +{}", nf(*d)))
                        .collect::<Vec<_>>()
                        .join("; ")
                ));
            }
            if !down.is_empty() {
                lines.push(format!(
                    "search terms losing clicks: {}",
                    down.iter()
                        .take(3)
                        .map(|(q, d)| format!("\"{q}\" {}", nf(*d)))
                        .collect::<Vec<_>>()
                        .join("; ")
                ));
            }
        }
        out.push(json!({"key":key,"label":label,"connected":true,"lines":lines}));
    }
    Ok(out)
}
pub async fn activity(search: &Search, company: &str) -> Result<Vec<String>, sqlx::Error> {
    gtm_engine::ledger::ensure_prices(&search.db)
        .await
        .map_err(|e| sqlx::Error::Protocol(e.to_string()))?;
    let rows:Vec<Value>=sqlx::query_scalar("select jsonb_build_object('at',to_char(l.at,'YYYY-MM-DD'),'action',l.action_key,'label',p.label,'ref',l.ref,'why',l.why,'note',l.note,'credits',l.credits::float8) from ledger l left join price_list p on p.action_key=l.action_key where l.company_id::text=$1 and l.status in ('reserved','settled') and not(l.credits=0 and l.usd_cost=0 and l.status='settled' and l.note='') order by l.at desc limit 10").bind(company).fetch_all(&search.db).await?;
    Ok(rows
        .iter()
        .map(|r| {
            let label = plain_label(&s(&r["action"]), r["label"].as_str(), &s(&r["ref"]));
            let credits = r["credits"].as_f64().unwrap_or(0.0);
            format!(
                "{} {} [{}] {}{}",
                s(&r["at"]),
                label,
                if s(&r["why"]).is_empty() {
                    "asked".into()
                } else {
                    s(&r["why"])
                },
                s(&r["note"]),
                if credits == 0.0 {
                    String::new()
                } else {
                    let n = format!("{:.6}", credits / 100.0);
                    format!(" · ${}", n.trim_end_matches('0').trim_end_matches('.'))
                }
            )
        })
        .collect())
}
pub(crate) fn plain_label(action: &str, label: Option<&str>, reference: &str) -> String {
    if action == "outbound.data" || action == "abm.data" {
        let op = reference.split(',').next().unwrap_or("").trim();
        for (re, l) in [
            (r"^(email\.verify|wf\.check)", "Checked contact details"),
            (
                r"^(email|domain\.emails|decision_maker|people|person|web\.people|wf|enrich)",
                "Looked up contact details",
            ),
            (
                r"^(compan|maps|crm|tech|domain)",
                "Looked up company details",
            ),
            (
                r"^(signal|hiring|social|instagram|meta_ads)",
                "Checked buying signals",
            ),
            (r"^(web|research)", "Researched on the web"),
        ] {
            if super::jre(re, "").is_match(op) {
                return l.into();
            }
        }
        return match op {
            "judge" => "Checked fit",
            "search" => "Searched for accounts",
            "branch" => "Sorted rows",
            _ => "Looked up contact details",
        }
        .into();
    }
    match action {
        "search.serp_analyze" => "Read the top Google results".into(),
        "search.rank_check" => "Checked rankings".into(),
        "search.content_audit" => "Checked your pages".into(),
        "search.page_audit" => "Checked a page".into(),
        "search.topical_map" => "Mapped your topics".into(),
        "search.ai_visibility" => "Checked AI answers".into(),
        "search.ai_probe" => "Asked the AIs".into(),
        "search.read_page" => "Read your article from a link".into(),
        "search.publish_check" => "Checked a published page".into(),
        "search.writing" => "Written by your AI".into(),
        "social.writing" => "Written by your AI".into(),
        "newsletter.writing" => "Written by your AI".into(),
        "social.watch_check" => "Checked watched profiles".into(),
        "social.viral_search" => "Searched for viral posts".into(),
        "ads.keyword_plan" => "Built a Google Ads keyword plan".into(),
        "social.competitor_research" => "Read competitors on LinkedIn".into(),
        "competitors.ads_linkedin" => "Checked competitors' LinkedIn ads".into(),
        "competitors.ads_google" => "Checked competitors' Google ads".into(),
        "competitors.ads_meta" => "Checked competitors' Meta ads".into(),
        "competitors.ads_tiktok" => "Checked competitors' TikTok ads".into(),
        "competitors.ad_read" => "Read competitors' ad pictures".into(),
        "competitors.landing_shot" => "Screenshots of competitors' landing pages".into(),
        "competitors.paid_keywords" => "Read competitors' Google Ads keywords".into(),
        "competitors.people_posts" => "Read competitor people's LinkedIn posts".into(),
        "outbound.enrich_signal" => "Researched each row".into(),
        "outbound.enrich_person" => "Found the right person".into(),
        "outbound.enrich_email" => "Found work emails".into(),
        "outbound.enrich_phone" => "Found phone numbers".into(),
        "outbound.verify_email" => "Checked emails".into(),
        "outbound.find_accounts" => "Found accounts".into(),
        "abm.signal_refresh" => "Checked account news and hiring".into(),
        "abm.job_change" => "Checked if past champions moved jobs".into(),
        "abm.provider_sync" => "Synced website visitors".into(),
        "abm.ads_sync" => "Pulled LinkedIn ad results".into(),
        "abm.ad_picture" => "Made an ad picture per account".into(),
        "competitors.monitor_check" => "Checked competitors".into(),
        "competitors.watch_daily" => "Checked competitors for changes".into(),
        "search.competitor_structure" => "Read how competitors structure their sites".into(),
        "brain.reread" => "Re-read your website".into(),
        "workspace.site_read" => "Read your website".into(),
        _ => label.unwrap_or(action).into(),
    }
}
