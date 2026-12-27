//! Proposed segments (Node `outbound/segments.ts`): cut a table by facts you can see (where listed, category, size,
//! place, hiring, ads, a filled enrichment), each slice with its count and a suggested angle. Saving one makes a saved
//! view on the table (Node `tabletools.saveView`, ported here as `save_view`).

use super::{Result, s, say};
use crate::toolkit::js;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

fn re(p: &str) -> regex::Regex {
    regex::Regex::new(p).expect("re")
}
static SKIP: LazyLock<regex::Regex> = LazyLock::new(|| {
    re(
        "^(company|company_name|name|full_name|first_name|last_name|domain|website|url|linkedin|linkedin_url|email|work_email|personal_email|phone|address|profile_url|id|notes?|description|about|summary|title_raw)$",
    )
});
static INTERNAL: LazyLock<regex::Regex> = LazyLock::new(|| {
    re(
        "(^|_)(abm|last_play|play|plays|at|date|dates|created|updated|added|changed|id|ids|uuid|score|fit|stage|priority|owner|dnc|never_contact|customer|hot|status|tier|position|row|run|verdict|reason|first_line|subject|body|message|email_sources|sources)($|_)",
    )
});
static MEANINGFUL: LazyLock<regex::Regex> = LazyLock::new(|| {
    re(
        "route|title|role|seniority|department|function|persona|industry|category|vertical|sector|employ|headcount|size|country|state|city|region|location|signal|hiring|job_post|funding|raised|tech|stack|listed_in|source|ads|news|trigger",
    )
});
static SIGNAL: LazyLock<regex::Regex> = LazyLock::new(|| {
    re("(^|_)(route|signal|signals|hiring|funding|raised|news|trigger|tech|stack|ads)($|_)")
});
static TITLE: LazyLock<regex::Regex> =
    LazyLock::new(|| re("(^|_)(title|job_title|role|position_title)$"));
static DATEISH: LazyLock<regex::Regex> = LazyLock::new(|| {
    re(r"(?i)^\d{4}-\d{2}-\d{2}|^\d{1,2}/\d{1,2}/\d{2,4}$|^(mon|tue|wed|thu|fri|sat|sun)[a-z]*,? ")
});
static SIZEY: LazyLock<regex::Regex> = LazyLock::new(|| re("employ|headcount|size"));
static NUM: LazyLock<regex::Regex> = LazyLock::new(|| re(r"^\s*[\d,.]+\s*$"));
const SIZE: [(&str, f64, f64); 5] = [
    ("1–10", 1., 10.),
    ("11–50", 11., 50.),
    ("51–200", 51., 200.),
    ("201–1,000", 201., 1000.),
    ("1,000+", 1001., 10_000_000.),
];
const YES: [&str; 4] = ["yes", "true", "y", "1"];

fn is_num(v: &str) -> bool {
    NUM.is_match(v)
}
fn to_num(v: &str) -> f64 {
    let t = v.replace(',', "");
    let t = js::trim(&t);
    if t.is_empty() {
        0.
    } else {
        t.parse().unwrap_or(f64::NAN)
    }
}

#[derive(Debug, Clone)]
struct Seg {
    id: String,
    name: String,
    col: String,
    label: String,
    filters: Value,
    count: usize,
    share: f64,
    angle: String,
    rows: String,
}

/// Slices worth their own campaign: big enough to test (at least 2% of rows, 5 minimum), small enough to mean something.
pub async fn propose_segments(db: &PgPool, table: &str) -> Result<Value> {
    let total: i32 = sqlx::query_scalar("select count(*)::int from rows where table_id::text = $1")
        .bind(table)
        .fetch_one(db)
        .await?;
    let total = total as usize;
    if total < 10 {
        return Ok(json!({ "total": total, "segments": [] }));
    }
    static NON: LazyLock<regex::Regex> = LazyLock::new(|| re("[^a-z0-9]+"));
    let cols: Vec<gtm_engine::ColumnRecord> = gtm_engine::tables::get_columns(db, table)
        .await?
        .into_iter()
        .filter(|c| {
            js::truthy(&c.config["fact"])
                || (!SKIP.is_match(&c.key)
                    && ![
                        "action", "link", "ai", "research", "formula", "branch", "wait",
                    ]
                    .contains(&c.kind.as_str())
                    && !INTERNAL.is_match(&c.key)
                    && !INTERNAL.is_match(&NON.replace_all(&c.name.to_lowercase(), "_"))
                    && (MEANINGFUL.is_match(&c.key)
                        || MEANINGFUL.is_match(&c.name.to_lowercase())
                        || c.kind == "enrichment"))
        })
        .collect();
    let min = 5usize.max((total as f64 * 0.02).ceil() as usize);
    let max = (total as f64 * 0.8).floor() as usize;
    let mut out: Vec<Seg> = vec![];
    for c in &cols {
        let vals: Vec<String> = sqlx::query_scalar(
            "select coalesce(nullif(trim(c.value->>'display'), ''), '') from rows r left join cells c on c.row_id = r.id and c.column_id = $2 and c.status = 'done' where r.table_id::text = $1 order by r.position, r.id",
        )
        .bind(table)
        .bind(c.id)
        .fetch_all(db)
        .await?;
        let filled: Vec<&String> = vals.iter().filter(|v| !v.is_empty()).collect();
        if filled.len() < min {
            continue;
        }
        let avg_len = filled
            .iter()
            .map(|v| v.encode_utf16().count())
            .sum::<usize>() as f64
            / filled.len() as f64;
        if filled.iter().filter(|v| DATEISH.is_match(v)).count() as f64 > filled.len() as f64 / 3. {
            continue;
        }
        let label = if TITLE.is_match(&c.key) {
            "Job title".to_owned()
        } else if SIGNAL.is_match(&c.key) {
            "Signal".into()
        } else if SIZEY.is_match(&c.key) {
            "Company size".into()
        } else if re("industry|category|vertical|sector").is_match(&c.key) {
            "Industry".into()
        } else {
            c.name.clone()
        };
        let sig = |test: &dyn Fn(&str) -> bool| {
            hex::encode(Sha256::digest(
                vals.iter()
                    .map(|v| if test(v) { '1' } else { '0' })
                    .collect::<String>()
                    .as_bytes(),
            ))
        };
        let mut push = |name: String,
                        filters: Value,
                        n: usize,
                        kind: &str,
                        value: Option<&str>,
                        test: &dyn Fn(&str) -> bool| {
            if n >= min && n <= max {
                out.push(Seg {
                    id: format!("{}:{name}", c.key),
                    name,
                    col: c.key.clone(),
                    label: label.clone(),
                    filters,
                    count: n,
                    share: n as f64 / total as f64,
                    angle: format!(
                        "{kind}{}",
                        value
                            .filter(|v| !v.is_empty())
                            .map_or(String::new(), |v| format!("|{v}"))
                    ),
                    rows: sig(test),
                });
            }
        };
        if SIZEY.is_match(&c.key) && filled.iter().all(|v| is_num(v)) {
            for (lbl, a, b) in SIZE {
                let n = filled
                    .iter()
                    .filter(|v| to_num(v) >= a && to_num(v) <= b)
                    .count();
                push(
                    format!("{lbl} people"),
                    json!([{ "col": c.key, "op": "gt", "value": js::num_str(a - 1.) }, { "col": c.key, "op": "lt", "value": js::num_str(b + 1.) }]),
                    n,
                    "size",
                    Some(lbl),
                    &|v: &str| !v.is_empty() && is_num(v) && to_num(v) >= a && to_num(v) <= b,
                );
            }
            continue;
        }
        if filled.iter().all(|v| is_num(v)) {
            continue;
        }
        static NOTHING: LazyLock<regex::Regex> =
            LazyLock::new(|| re("(?i)^(not now|same job|nothing new|other|no|none|tier 3)$"));
        let mut order: Vec<String> = vec![];
        let mut counts: HashMap<String, (String, usize)> = HashMap::new();
        for v in &filled {
            if SIGNAL.is_match(&c.key) && NOTHING.is_match(js::trim(v)) {
                continue;
            }
            let k = v.to_lowercase();
            if !counts.contains_key(&k) {
                order.push(k.clone());
            }
            counts.entry(k).or_insert(((*v).clone(), 0)).1 += 1;
        }
        let mut distinct: Vec<(String, usize)> = order.iter().map(|k| counts[k].clone()).collect();
        distinct.sort_by_key(|a| std::cmp::Reverse(a.1));
        let eq = |d: String| move |v: &str| v.to_lowercase() == d.to_lowercase();
        if distinct.len() <= 3
            && distinct
                .iter()
                .any(|d| YES.contains(&d.0.to_lowercase().as_str()))
        {
            let y = distinct
                .iter()
                .find(|d| YES.contains(&d.0.to_lowercase().as_str()))
                .cloned()
                .expect("yes");
            push(
                format!("{label}: yes"),
                json!([{ "col": c.key, "op": "is", "value": y.0 }]),
                y.1,
                "yes",
                Some(&label),
                &eq(y.0.clone()),
            );
            continue;
        }
        if TITLE.is_match(&c.key) && distinct.len() > 15 {
            for d in distinct.iter().take(3) {
                push(
                    d.0.clone(),
                    json!([{ "col": c.key, "op": "is", "value": d.0 }]),
                    d.1,
                    "title",
                    Some(&d.0),
                    &eq(d.0.clone()),
                );
            }
            continue;
        }
        if distinct.len() >= 2 && distinct.len() <= 15 && avg_len <= 40. {
            let kind = if re("listed_in|source").is_match(&c.key) {
                "listed"
            } else if re("country|region|city|state|location").is_match(&c.key) {
                "place"
            } else {
                "value"
            };
            for d in distinct.iter().take(4) {
                push(
                    d.0.clone(),
                    json!([{ "col": c.key, "op": "is", "value": d.0 }]),
                    d.1,
                    kind,
                    Some(&d.0),
                    &eq(d.0.clone()),
                );
            }
            continue;
        }
        if SIGNAL.is_match(&c.key) && (filled.len() as f64) < total as f64 * 0.9 {
            let name = if distinct.len() == 1 {
                distinct[0].0.clone()
            } else if c.key.contains("hiring") {
                "Hiring for a role".into()
            } else {
                format!("{}: has one", c.name)
            };
            push(
                name,
                json!([{ "col": c.key, "op": "filled" }]),
                filled.len(),
                "has",
                Some(&c.name),
                &|v: &str| !v.is_empty(),
            );
            continue;
        }
        if c.kind != "input" && (filled.len() as f64) < total as f64 * 0.9 {
            push(
                format!("Has {}", label.to_lowercase()),
                json!([{ "col": c.key, "op": "filled" }]),
                filled.len(),
                "has",
                Some(&label),
                &|v: &str| !v.is_empty(),
            );
        }
    }
    let rank = |s: &Seg| (0.25 - s.share).abs() - if s.col == "listed_in" { 0.5 } else { 0. };
    out.sort_by(|a, b| rank(a).total_cmp(&rank(b)));
    let mut per: HashMap<String, usize> = HashMap::new();
    let mut same: HashSet<String> = HashSet::new();
    let pick: Vec<Seg> = out
        .into_iter()
        .filter(|s| {
            let n = *per.get(&s.col).unwrap_or(&0);
            if n >= 3 || same.contains(&s.rows) {
                return false;
            }
            per.insert(s.col.clone(), n + 1);
            same.insert(s.rows.clone());
            true
        })
        .take(8)
        .collect();
    let angles = angles_for(&pick).await;
    Ok(json!({
        "total": total,
        "segments": pick.iter().enumerate().map(|(i, s)| json!({
            "id": s.id, "name": s.name, "col": s.col, "label": s.label, "filters": s.filters, "count": s.count, "share": js::jnum(s.share),
            "angle": angles.get(i).cloned().unwrap_or_default(),
        })).collect::<Vec<_>>(),
    }))
}

fn plain_angle(angle: &str) -> String {
    let mut it = angle.split('|');
    let kind = it.next().unwrap_or("");
    let value = it.next();
    let v = value.unwrap_or("undefined");
    match kind {
        "listed" if v == "Google Maps" => {
            "Local owners: no greeting, one line on the job they do every day.".into()
        }
        "listed" => format!("Open with where you found them: \"I found you on {v}.\""),
        "size" => format!("What breaks for a team of {v} people, and the fix that fits that size."),
        "place" => format!("A proof point from {v}: a business nearby that you helped."),
        "yes" => format!(
            "Why now: say what you saw ({}) in the first line.",
            v.to_lowercase()
        ),
        "title" => format!("Open on what a {v} owns, and the result they get."),
        "value" if re(r"^\d{4}-").is_match(v) => String::new(),
        "has" => format!(
            "Lead with the {} you found; it's the reason to write this week.",
            v.to_lowercase()
        ),
        _ => format!("Lead with a result for another {v} business."),
    }
}

async fn angles_for(segs: &[Seg]) -> Vec<String> {
    let plain: Vec<String> = segs.iter().map(|s| plain_angle(&s.angle)).collect();
    if super::writer_mock() || segs.is_empty() {
        return plain;
    }
    let list = json!(
        segs.iter()
            .map(|s| json!({ "segment": s.name, "column": s.label, "rows": s.count }))
            .collect::<Vec<_>>()
    );
    let prompt = format!(
        "For each B2B prospect segment below, suggest one angle for a cold email: a single line naming what to lead with and why it fits that segment. No copy, no greetings, under 20 words each.\nSegments: {}\nReply with only {{\"angles\": [\"...\", ...]}} in the same order.",
        serde_json::to_string(&list).unwrap_or_default()
    );
    let Ok(text) = super::cli_turn(&prompt, true, 120_000).await else {
        return plain;
    };
    let a = super::json_in(&text)
        .map(|j| j["angles"].clone())
        .unwrap_or_default();
    match a.as_array() {
        Some(a) if a.len() == segs.len() => {
            a.iter().map(|x| js::slice(&js::string(x), 160)).collect()
        }
        _ => plain,
    }
}

/// Node `tabletools.saveView`: a named view (filters, sort, hidden columns) on a table.
pub async fn save_view(
    db: &PgPool,
    table: &str,
    name: &str,
    spec: &Value,
    by: &str,
    id: Option<&str>,
) -> Result<Value> {
    let n = js::slice(js::trim(name), 60);
    if n.is_empty() {
        return say("Name the view");
    }
    let take = |v: &Value, k: usize| {
        json!(
            v.as_array()
                .map(|a| a.iter().take(k).cloned().collect::<Vec<_>>())
                .unwrap_or_default()
        )
    };
    let clean = json!({ "filters": take(&spec["filters"], 20), "sort": spec.get("sort").cloned().unwrap_or(Value::Null), "hidden": take(&spec["hidden"], 200) });
    Ok(match id {
        Some(id) => sqlx::query_scalar("update table_views set name = $3, spec = $4 where id::text = $1 and table_id::text = $2 returning jsonb_build_object('id', id, 'name', name, 'spec', spec)")
            .bind(id)
            .bind(table)
            .bind(&n)
            .bind(&clean)
            .fetch_one(db)
            .await?,
        None => sqlx::query_scalar("insert into table_views (table_id, name, spec, created_by) values ($1::uuid,$2,$3,$4) returning jsonb_build_object('id', id, 'name', name, 'spec', spec)")
            .bind(table)
            .bind(&n)
            .bind(&clean)
            .bind(by)
            .fetch_one(db)
            .await?,
    })
}

/// Save chosen segments as views on the table.
pub async fn save_segments(
    db: &PgPool,
    table: &str,
    segs: &[Value],
    by: &str,
) -> Result<Vec<Value>> {
    let mut out = vec![];
    for sg in segs.iter().take(12) {
        let filters = if sg["filters"].is_null() {
            json!([])
        } else {
            sg["filters"].clone()
        };
        out.push(
            save_view(
                db,
                table,
                &s(&sg["name"]),
                &json!({ "filters": filters, "sort": null, "hidden": [] }),
                by,
                None,
            )
            .await?,
        );
    }
    Ok(out)
}
