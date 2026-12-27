//! Every two weeks: a schedule repeating every two weeks runs on its
//! weekday at its time, and the worker moves it exactly 14 days on from the run it queued, also after the Mac slept
//! through a run and across a daylight-saving change.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use chrono::{DateTime, Utc};
use gtm_areas::b::schedules;
use gtm_db::testing::TempPg;

const CO: &str = "00000000-0000-4000-8000-0000000000b2";

fn t(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .expect("time")
        .with_timezone(&Utc)
}

async fn next_at(db: &sqlx::PgPool) -> DateTime<Utc> {
    sqlx::query_scalar(
        "select next_at from agent_schedules where company_id = $1::uuid and id = 'task:two'",
    )
    .bind(CO)
    .fetch_one(db)
    .await
    .expect("next_at")
}

#[tokio::test]
async fn every_two_weeks_runs_14_days_apart() {
    let Some(pg) = TempPg::start().await else {
        assert!(
            std::env::var_os("PG_BIN").is_none(),
            "Postgres didn't start or a migration failed"
        );
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Brightloom')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("workspace");
    // Thursdays at 08:00 New York, every two weeks; first due Thu 4 Mar 2027 (EST).
    sqlx::query(
        "insert into agent_schedules (company_id, id, agent, name, job, input, frequency, weekday, time, enabled, next_at)
         values ($1::uuid, 'task:two', 'linkedin', 'Fortnightly post', 'plan.task', '{}'::jsonb, 'biweekly', 4, '08:00', true, $2)",
    )
    .bind(CO)
    .bind(t("2027-03-04T13:00:00Z"))
    .execute(&db)
    .await
    .expect("a biweekly schedule is allowed");

    // Due: queued once, next 14 days on.
    let n = schedules::tick(&db, t("2027-03-04T13:00:30Z"))
        .await
        .expect("tick");
    assert_eq!(n, 1);
    assert_eq!(next_at(&db).await, t("2027-03-18T12:00:00Z"));

    // The Mac slept through 18 Mar and woke on 25 Mar: the missed run is too late to catch up, and the next is
    // 1 Apr (still on the cycle), never 25 Mar's own week or a week after waking.
    sqlx::query("update jobs set state = 'done' where company_id = $1::uuid")
        .bind(CO)
        .execute(&db)
        .await
        .expect("done");
    schedules::tick(&db, t("2027-03-25T15:00:00Z"))
        .await
        .expect("tick");
    assert_eq!(next_at(&db).await, t("2027-04-01T12:00:00Z"));

    // Work and Activity say it in words.
    let rows = schedules::rows_of(&db, CO).await.expect("rows");
    assert_eq!(
        schedules::job(rows.iter().find(|r| r.id == "task:two").expect("ours"))["when"],
        "Every 2 weeks on Thursday 08:00"
    );

    // Other repeats are unchanged by the cycle helper.
    let weekly = serde_json::json!({ "frequency": "weekly", "weekday": 4, "time": "08:00" });
    let after = t("2027-03-04T13:00:30Z").timestamp_millis();
    assert_eq!(
        schedules::on_cycle(&weekly, 0, after, "America/New_York"),
        schedules::next_run(&weekly, after, "America/New_York")
    );
}
