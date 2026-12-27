//! Four numbers from real events (Node `outbound/metrics.ts`): reply rate, positive reply rate, bounce rate and
//! contacts per lead. No open rate: tracking is off. Auto-replies are counted apart.

use super::Result;
use serde_json::Value;
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};

/// Positive intents from the reply inbox.
pub const POSITIVE: [&str; 5] = [
    "interested",
    "more_info",
    "meeting",
    "price",
    "wrong_person",
];

#[derive(Debug, Clone, Default)]
pub struct Numbers {
    pub label: String,
    pub contacts: f64,
    pub sent: f64,
    pub replies: f64,
    pub auto: f64,
    pub positive: f64,
    pub bounces: f64,
    pub optouts: f64,
    pub meetings: f64,
    pub reply_rate: f64,
    pub positive_rate: f64,
    pub bounce_rate: f64,
    pub per_lead: Option<f64>,
}
impl Numbers {
    pub(crate) fn rated(mut self) -> Self {
        let r = |a: f64, b: f64| if b != 0. { a / b } else { 0. };
        self.reply_rate = r(self.replies, self.contacts);
        self.positive_rate = r(self.positive, self.contacts);
        self.bounce_rate = r(self.bounces, self.sent);
        self.per_lead =
            (self.positive != 0.).then(|| crate::toolkit::js::round(self.contacts / self.positive));
        self
    }
}

/// The Monday (UTC) of a time's week, as yyyy-mm-dd.
pub fn monday(at: chrono::DateTime<chrono::Utc>) -> String {
    use chrono::Datelike;
    let d = at.date_naive();
    let back = i64::from(d.weekday().num_days_from_monday());
    (d - chrono::Duration::days(back))
        .format("%Y-%m-%d")
        .to_string()
}
pub fn parse_at(v: &Value) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(v.as_str()?)
        .ok()
        .map(|d| d.with_timezone(&chrono::Utc))
}

/// Every event in the window with what it maps back to (our send's variant, plan and play).
pub async fn load_events(db: &PgPool, ws: &str, days: i64) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(
        "select to_jsonb(x) from (select e.kind, e.campaign_id, lower(e.email) as email, e.mailbox, e.step, e.at, s.variant, s.plan_id, s.segment, s.segment_ref, t.id as table_id, r.play_id, p.name as play_name,
                coalesce(oc.name, s.campaign_name) as campaign_name
           from outbound_events e left join sends s on s.id = e.send_id left join tables t on t.id = s.table_id
           left join play_runs r on r.id = t.play_run_id left join plays p on p.id = r.play_id
           left join outbound_campaigns oc on oc.workspace_id = e.workspace_id and oc.external_id = e.campaign_id
          where e.workspace_id::text = $1 and e.at > now() - ($2 || ' days')::interval order by e.at) x",
    )
    .bind(ws)
    .bind(days.to_string())
    .fetch_all(db)
    .await?)
}

async fn positives(db: &PgPool, ws: &str) -> Result<(HashSet<String>, HashSet<String>)> {
    let pos: Vec<Option<String>> = sqlx::query_scalar(
        "select lower(email) from outbound_replies where workspace_id::text = $1 and intent = any($2)",
    )
    .bind(ws)
    .bind(POSITIVE.map(String::from).to_vec())
    .fetch_all(db)
    .await?;
    let met: Vec<Option<String>> = sqlx::query_scalar(
        "select lower(email) from outbound_bookings where workspace_id::text = $1 and status <> 'cancelled'",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    Ok((
        pos.into_iter().flatten().collect(),
        met.into_iter().flatten().collect(),
    ))
}

fn txt(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        v => Some(super::s(v)),
    }
}

/// The numbers grouped one way, in the order each group first appears. Each person counts once per group.
pub async fn numbers_by(
    db: &PgPool,
    ws: &str,
    dim: &str,
    ev: &[Value],
) -> Result<Vec<(String, Numbers)>> {
    let (pos, met) = positives(db, ws).await?;
    struct G {
        n: Numbers,
        contacts: HashSet<String>,
        replied: HashSet<String>,
        positive: HashSet<String>,
        meet: HashSet<String>,
    }
    let mut order: Vec<String> = vec![];
    let mut groups: HashMap<String, G> = HashMap::new();
    let key_of_send =
        |e: &Value| format!("{}|{}", super::s(&e["campaign_id"]), super::s(&e["email"]));
    let mut sent_by: HashMap<String, &Value> = HashMap::new();
    for e in ev {
        if e["kind"] == "sent" && crate::toolkit::js::truthy(&e["email"]) {
            sent_by.entry(key_of_send(e)).or_insert(e);
        }
    }
    for e in ev {
        let s = sent_by.get(&key_of_send(e)).copied().unwrap_or(e);
        let k: Option<(String, String)> = match dim {
            "campaign" => txt(&e["campaign_id"])
                .filter(|c| !c.is_empty())
                .map(|c| (c.clone(), txt(&e["campaign_name"]).unwrap_or(c))),
            "variant" => match (txt(&s["plan_id"]), txt(&s["variant"])) {
                (Some(p), Some(v)) if !p.is_empty() && !v.is_empty() => {
                    Some((format!("{p}|{v}"), v))
                }
                _ => None,
            },
            "mailbox" => txt(&s["mailbox"])
                .or_else(|| txt(&e["mailbox"]))
                .filter(|m| !m.is_empty())
                .map(|m| (m.clone(), m)),
            "play" => match txt(&s["play_id"]) {
                Some(p) if !p.is_empty() => Some((p, txt(&s["play_name"]).unwrap_or_default())),
                _ => Some(("other".into(), "Other tables".into())),
            },
            "week" => parse_at(&s["at"])
                .or_else(|| parse_at(&e["at"]))
                .map(|a| (monday(a), monday(a))),
            "segment" => txt(&s["segment_ref"])
                .filter(|r| !r.is_empty())
                .map(|r| (r, txt(&s["segment"]).unwrap_or_else(|| "Segment".into()))),
            _ => None,
        };
        let Some((key, label)) = k else { continue };
        if !groups.contains_key(&key) {
            order.push(key.clone());
        }
        let g = groups.entry(key).or_insert_with(|| G {
            n: Numbers {
                label,
                ..Default::default()
            },
            contacts: HashSet::new(),
            replied: HashSet::new(),
            positive: HashSet::new(),
            meet: HashSet::new(),
        });
        let email = txt(&e["email"]).filter(|x| !x.is_empty());
        match e["kind"].as_str().unwrap_or("") {
            "sent" => {
                g.n.sent += 1.;
                if let Some(m) = email {
                    g.contacts.insert(m);
                }
            }
            kind @ ("reply" | "interest") => {
                if let Some(m) = email {
                    g.replied.insert(m.clone());
                    if kind == "interest" || pos.contains(&m) {
                        g.positive.insert(m.clone());
                    }
                    if met.contains(&m) {
                        g.meet.insert(m);
                    }
                }
            }
            "auto_reply" => g.n.auto += 1.,
            "bounce" => g.n.bounces += 1.,
            "opt_out" => g.n.optouts += 1.,
            _ => {}
        }
    }
    Ok(order
        .into_iter()
        .map(|k| {
            let g = groups.remove(&k).expect("group");
            let n = Numbers {
                contacts: g.contacts.len() as f64,
                replies: g.replied.len() as f64,
                positive: g.positive.len() as f64,
                meetings: g.meet.len() as f64,
                ..g.n
            }
            .rated();
            (k, n)
        })
        .collect())
}

/// Median minutes from a reply arriving to our answer going out.
pub async fn median_reply_minutes(db: &PgPool, ws: &str) -> Result<Option<f64>> {
    let r: Vec<f64> = sqlx::query_scalar(
        "select (extract(epoch from (answered_at - received_at)) / 60)::float8 from outbound_replies
          where workspace_id::text = $1 and answered_at is not null and received_at > now() - interval '56 days' order by 1",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    Ok((!r.is_empty()).then(|| crate::toolkit::js::round(r[r.len() / 2])))
}

pub async fn has_real_events(db: &PgPool, ws: &str) -> Result<bool> {
    Ok(sqlx::query_scalar::<_, i32>(
        "select 1 from outbound_events where workspace_id::text = $1 and kind = 'sent' limit 1",
    )
    .bind(ws)
    .fetch_optional(db)
    .await?
    .is_some())
}
