//! The health watch (the app's `pipeline/b/health.ts` checks + `pipeline/ops/watch.ts` runWatch/openAlerts): every 10
//! minutes on the worker (b_health). The worker's minute tick writes a heartbeat. Alerts live in ops_alerts (this
//! watch's keys start "b:"): ADMIN_EMAILS get one email when an alert opens (again daily while it lasts) and one when it
//! clears, through the mail adapter (`b::mail::send_alert_mail`; off without email set up). A check that can't run is
//! skipped.
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

#[derive(Debug, Clone, PartialEq)]
pub struct Alert {
    pub key: String,
    /// warn | bad
    pub level: &'static str,
    pub title: String,
    pub detail: String,
}

pub const HEARTBEAT_MIN: f64 = 5.;
pub const WAITING_JOBS: i64 = 5;
pub const FAILED_JOBS_DAY: i64 = 3;
pub const SLOW_VIEW_MS: f64 = 1_500.;
pub const SLOW_VIEWS_HOUR: i64 = 5;

fn short(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(110)
        .collect()
}

/// A process says it's alive (the worker every minute).
pub async fn beat(db: &PgPool, name: &str, detail: &Value) -> Result<(), sqlx::Error> {
    sqlx::query("insert into ops_heartbeats (name, at, detail) values ($1, now(), $2) on conflict (name) do update set at = now(), detail = excluded.detail")
        .bind(name)
        .bind(detail)
        .execute(db)
        .await
        .map(|_| ())
}

/// The new stack's checks (the app's bChecks), on this worker's own queue.
pub async fn b_checks(db: &PgPool) -> Vec<Alert> {
    let mut out = Vec::new();
    // 1. The worker: its minute tick writes a heartbeat.
    let hb: Option<f64> = sqlx::query_scalar(
        "select extract(epoch from now() - at)::float8 / 60 from ops_heartbeats where name = 'worker'",
    )
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    if hb.is_none_or(|m| m > HEARTBEAT_MIN) {
        out.push(Alert {
            key: "b:worker_down".into(),
            level: "bad",
            title: hb.map_or_else(
                || "The worker has never started".into(),
                |m| format!("The worker is down: no heartbeat for {} minutes", m.round()),
            ),
            detail: "Background jobs, schedules and sends are waiting. On the server: docker compose ps, then docker compose restart worker (logs: docker compose logs worker).".into(),
        });
    }
    // 2. Jobs waiting with nobody on them, and jobs failing.
    if let Ok(r) = sqlx::query(
        "select count(*) filter (where state = 'queued' and created_at < now() - interval '15 minutes') as waiting,
           count(*) filter (where state = 'failed' and coalesce(done_at, created_at) > now() - interval '1 day') as failed from jobs",
    )
    .fetch_one(db)
    .await
    {
        let (waiting, failed): (i64, i64) = (r.get("waiting"), r.get("failed"));
        if waiting > WAITING_JOBS {
            out.push(Alert {
                key: "b:jobs_waiting".into(),
                level: "bad",
                title: format!("{waiting} jobs have waited over 15 minutes"),
                detail: "The worker is slow or stuck: check docker compose logs worker.".into(),
            });
        }
        if failed >= FAILED_JOBS_DAY {
            let top = sqlx::query(
                "select kind, count(*) as n, left(max(error), 120) as err from jobs
                 where state = 'failed' and coalesce(done_at, created_at) > now() - interval '1 day' group by kind order by 2 desc limit 3",
            )
            .fetch_all(db)
            .await
            .unwrap_or_default();
            out.push(Alert {
                key: "b:jobs_failing".into(),
                level: "warn",
                title: format!("{failed} jobs failed today"),
                detail: top
                    .iter()
                    .map(|t| {
                        format!(
                            "{} × {}: {}",
                            t.get::<i64, _>("n"),
                            t.get::<String, _>("kind"),
                            short(&t.get::<Option<String>, _>("err").unwrap_or_default())
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            });
        }
    }
    // 3. The queue's own failures (the worker's tasks themselves; a task that ran out of tries stays with its error).
    let q2: Option<i64> = sqlx::query_scalar(
        "select count(*) from pipeline.job_queue where attempts >= max_attempts and last_error is not null and updated_at > now() - interval '1 day'",
    )
    .fetch_one(db)
    .await
    .ok();
    if let Some(n) = q2.filter(|n| *n >= FAILED_JOBS_DAY) {
        out.push(Alert {
            key: "b:queue_failing".into(),
            level: "warn",
            title: format!("{n} queue tasks failed today"),
            detail: "docker compose logs worker shows the errors.".into(),
        });
    }
    // 4. Slow views in the last hour.
    let slow = sqlx::query(
        "select view, count(*) as n, avg(ms)::int as ms from ops_slow_views where at > now() - interval '1 hour' group by view order by 2 desc limit 5",
    )
    .fetch_all(db)
    .await
    .unwrap_or_default();
    let n: i64 = slow.iter().map(|s| s.get::<i64, _>("n")).sum();
    if n >= SLOW_VIEWS_HOUR {
        out.push(Alert {
            key: "b:slow_views".into(),
            level: "warn",
            title: format!(
                "{n} slow page answers in the last hour (over {} s)",
                SLOW_VIEW_MS / 1000.
            ),
            detail: slow
                .iter()
                .map(|s| {
                    format!(
                        "{} × {} · {:.1} s on average",
                        s.get::<i64, _>("n"),
                        s.get::<String, _>("view"),
                        f64::from(s.get::<i32, _>("ms")) / 1000.
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
        });
    }
    out
}

/// What one run would email: (subject, text), or None when nothing changed. `news`, `reminders` are alerts; `cleared`
/// are the titles of alerts that stopped firing.
pub fn mail_for(
    news: &[Alert],
    reminders: &[Alert],
    cleared: &[String],
    app_url: &str,
) -> Option<(String, String)> {
    if news.is_empty() && reminders.is_empty() && cleared.is_empty() {
        return None;
    }
    let lines: Vec<String> = news
        .iter()
        .map(|a| format!("NEW · {}\n{}", a.title, a.detail))
        .chain(
            reminders
                .iter()
                .map(|a| format!("STILL OPEN · {}\n{}", a.title, a.detail)),
        )
        .chain(cleared.iter().map(|t| format!("FIXED · {t}")))
        .collect();
    let subject = if let Some(first) = news.first() {
        format!(
            "GTM Engineers health: {}{}",
            first.title,
            if news.len() > 1 {
                format!(" (+{})", news.len() - 1)
            } else {
                String::new()
            }
        )
    } else if !reminders.is_empty() {
        format!("GTM Engineers health: {} still open", reminders.len())
    } else {
        format!("GTM Engineers health: {} fixed", cleared.len())
    };
    Some((
        subject,
        format!("{}\n\nAdmin: {app_url}/admin", lines.join("\n\n")),
    ))
}

/// Open, refresh and clear alerts in `scope` (keys starting with it; "" = the old watch's, not "b:"); email what
/// changed through `send` (Err = not sent: the alerts stay un-emailed and go again next run). Returns the firing ones.
pub async fn run_watch<F, Fut>(db: &PgPool, firing: Vec<Alert>, scope: &str, send: F) -> Vec<Alert>
where
    F: FnOnce(String, String) -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    let open: Vec<(String, Option<chrono::DateTime<chrono::Utc>>, String)> =
        sqlx::query_as("select key, emailed_at, title from ops_alerts where resolved_at is null")
            .fetch_all(db)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|(k, _, _): &(String, _, _)| {
                if scope.is_empty() {
                    !k.starts_with("b:")
                } else {
                    k.starts_with(scope)
                }
            })
            .collect();
    let (mut news, mut reminders) = (Vec::new(), Vec::new());
    for a in &firing {
        let _ = sqlx::query(
            "insert into ops_alerts (key, level, title, detail) values ($1, $2, $3, $4)
             on conflict (key) do update set level = excluded.level, title = excluded.title, detail = excluded.detail, last_seen_at = now(),
               opened_at = case when ops_alerts.resolved_at is not null then now() else ops_alerts.opened_at end,
               emailed_at = case when ops_alerts.resolved_at is not null then null else ops_alerts.emailed_at end, resolved_at = null",
        )
        .bind(&a.key)
        .bind(a.level)
        .bind(&a.title)
        .bind(&a.detail)
        .execute(db)
        .await;
        match open.iter().find(|o| o.0 == a.key) {
            None => news.push(a.clone()),
            Some((_, emailed, _))
                if emailed.is_none_or(|e| chrono::Utc::now() - e > chrono::Duration::hours(24)) =>
            {
                reminders.push(a.clone())
            }
            Some(_) => {}
        }
    }
    let cleared: Vec<&(String, _, String)> = open
        .iter()
        .filter(|o| !firing.iter().any(|a| a.key == o.0))
        .collect();
    if !cleared.is_empty() {
        let keys: Vec<String> = cleared.iter().map(|c| c.0.clone()).collect();
        let _ = sqlx::query("update ops_alerts set resolved_at = now() where key = any($1)")
            .bind(&keys)
            .execute(db)
            .await;
    }
    let _ = sqlx::query("delete from ops_alerts where resolved_at < now() - interval '30 days'")
        .execute(db)
        .await;
    let titles: Vec<String> = cleared.iter().map(|c| c.2.clone()).collect();
    if let Some((subject, text)) = mail_for(&news, &reminders, &titles, &super::urls::app_url()) {
        match send(subject, text).await {
            Ok(()) => {
                let keys: Vec<String> = news
                    .iter()
                    .chain(&reminders)
                    .map(|a| a.key.clone())
                    .collect();
                if !keys.is_empty() {
                    let _ =
                        sqlx::query("update ops_alerts set emailed_at = now() where key = any($1)")
                            .bind(&keys)
                            .execute(db)
                            .await;
                }
            }
            Err(e) => eprintln!("health watch: email not sent: {e}"),
        }
    }
    firing
}

/// One run of the worker's watch (the app's runBWatch): old slow-view rows trimmed, alerts opened, refreshed or
/// cleared, ADMIN_EMAILS told of changes when email is on.
pub async fn run_b_watch(db: &PgPool) -> Vec<Alert> {
    let _ = sqlx::query("delete from ops_slow_views where at < now() - interval '7 days'")
        .execute(db)
        .await;
    let firing = b_checks(db).await;
    run_watch(db, firing, "b:", |s, t| async move {
        let r = super::mail::send_alert_mail(&s, &t).await;
        if r.sent {
            Ok(())
        } else {
            Err(r.error.unwrap_or_else(|| "not sent".into()))
        }
    })
    .await
}

/// Admin: the open alerts, worst first.
pub async fn open_alerts(db: &PgPool) -> Vec<Value> {
    sqlx::query("select key, level, title, detail, opened_at::text as opened_at from ops_alerts where resolved_at is null order by level = 'bad' desc, opened_at")
        .fetch_all(db)
        .await
        .unwrap_or_default()
        .iter()
        .map(|r| {
            json!({ "key": r.get::<String, _>("key"), "level": r.get::<String, _>("level"), "title": r.get::<String, _>("title"),
                "detail": r.get::<String, _>("detail"), "opened_at": r.get::<String, _>("opened_at") })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn a(k: &str, t: &str) -> Alert {
        Alert {
            key: k.into(),
            level: "bad",
            title: t.into(),
            detail: "d".into(),
        }
    }
    #[test]
    fn mail_words_as_the_app() {
        assert_eq!(mail_for(&[], &[], &[], "http://x"), None);
        let (s, t) = mail_for(
            &[a("b:x", "One"), a("b:y", "Two")],
            &[],
            &["Old".into()],
            "http://x",
        )
        .expect("mail");
        assert_eq!(s, "GTM Engineers health: One (+1)");
        assert_eq!(
            t,
            "NEW · One\nd\n\nNEW · Two\nd\n\nFIXED · Old\n\nAdmin: http://x/admin"
        );
        assert_eq!(
            mail_for(&[], &[a("k", "T")], &[], "u").expect("m").0,
            "GTM Engineers health: 1 still open"
        );
        assert_eq!(
            mail_for(&[], &[], &["T".into()], "u").expect("m").0,
            "GTM Engineers health: 1 fixed"
        );
    }
}
