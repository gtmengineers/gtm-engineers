//! Team and schedules (the app's `pipeline/actions/index.ts` and `pipeline/b/schedules.ts`): invite, change a role,
//! take someone off, switch company; read competitors now; a schedule's timing, budget, skip, run now, on/off.
use super::{AErr, AR, Cx, bad, g, sv};
use gtm_areas::b::iso_ms;
use gtm_areas::b::jobs::{Opts, enqueue};
use gtm_areas::b::schedules::{columns, from_row, next_run, on_cycle, value_of};
use gtm_areas::toolkit::js;
use serde_json::{Value, json};
use sqlx::Row;

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    match name {
        "frame.invite" => invite(cx, b).await,
        "frame.setRole" => set_role(cx, b).await,
        "frame.removeMember" => remove_member(cx, b).await,
        "frame.switchCompany" => {
            let hv = |k: &str| cx.h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("");
            let role = gtm_auth::own::switch_company(
                cx.db(),
                hv("cookie"),
                hv("authorization"),
                &sv(g(b, "companyId")),
            )
            .await?;
            Ok(json!({ "ok": true, "role": role.as_str() }))
        }
        "search.readCompetitors" => read_competitors(cx, b).await,
        "frame.updateSchedule" => {
            let next = update(cx, &sv(g(b, "id")), g(b, "value")).await?;
            Ok(json!({ "ok": true, "nextAt": next }))
        }
        "frame.scheduleBudget" => {
            let id = sv(g(b, "id"));
            let budget = Some(g(b, "budgetId"))
                .filter(|v| js::truthy(v))
                .map(js::string);
            if let Some(bid) = &budget {
                let ok: Option<i32> = sqlx::query_scalar("select 1 from spend_budgets where id = $1 and company_id = $2::uuid and deleted_at is null and not paused")
                    .bind(bid)
                    .bind(cx.co())
                    .fetch_optional(cx.db())
                    .await?;
                if ok.is_none() {
                    return Err(bad("That budget is gone or paused"));
                }
            }
            let r: Option<String> = sqlx::query_scalar("update agent_schedules set budget_id = $3, updated_at = now() where company_id = $1::uuid and id = $2 and not locked returning id")
                .bind(cx.co())
                .bind(&id)
                .bind(&budget)
                .fetch_optional(cx.db())
                .await?;
            if r.is_none() {
                return Err(bad("No such schedule, or your GTM Engineers team set it"));
            }
            Ok(json!({ "ok": true }))
        }
        "frame.skipSchedule" => {
            let next = skip_next(cx, &sv(g(b, "id")), js::truthy(g(b, "undo"))).await?;
            Ok(json!({ "ok": true, "nextAt": next }))
        }
        "frame.runSchedule" => {
            let id = sv(g(b, "id"));
            let r = sqlx::query(
                "select job, input from agent_schedules where company_id = $1::uuid and id = $2",
            )
            .bind(cx.co())
            .bind(&id)
            .fetch_optional(cx.db())
            .await?
            .ok_or_else(|| bad("No such schedule"))?;
            let (job, input): (String, Value) = (r.get("job"), r.get("input"));
            let (jid, _) = enqueue(
                cx.db(),
                cx.co(),
                &job,
                &input,
                Opts {
                    why: Some("asked"),
                    schedule_id: Some(&id),
                    user_id: cx.user_id(),
                    many: false,
                },
            )
            .await?;
            sqlx::query("update agent_schedules set last_job = $3::uuid where company_id = $1::uuid and id = $2")
                .bind(cx.co())
                .bind(&id)
                .bind(&jid)
                .execute(cx.db())
                .await?;
            Ok(json!({ "ok": true, "jobId": jid }))
        }
        "frame.saveSchedule" => {
            let st = sv(g(b, "state"));
            if st != "on" && st != "off" {
                return Err(bad("Only on or off"));
            }
            let id = sv(g(b, "id"));
            let r = sqlx::query(
                "select * from agent_schedules where company_id = $1::uuid and id = $2",
            )
            .bind(cx.co())
            .bind(&id)
            .fetch_optional(cx.db())
            .await?
            .ok_or_else(|| bad("That schedule is gone"))?;
            let mut v = value_of(&from_row(&r));
            v["on"] = json!(st == "on");
            update(cx, &id, &v).await?;
            Ok(json!({ "ok": true }))
        }
        _ => Err(AErr::Other(format!("no action {name}"))),
    }
}

async fn invite(cx: &Cx<'_>, b: &Value) -> AR {
    static EMAIL: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^[^\s@]+@[^\s@]+\.[^\s@]+$").expect("re"));
    let email = js::trim(&sv(g(b, "email"))).to_lowercase();
    if !EMAIL.is_match(&email) || super::len16(&email) > 200 {
        return Err(bad("Enter their work email"));
    }
    let role = g(b, "role")
        .as_str()
        .filter(|r| ["owner", "editor", "viewer"].contains(r))
        .unwrap_or("editor");
    let u = gtm_auth::own::user_by_email(cx.db(), &email, "").await?;
    let had: Option<i32> = sqlx::query_scalar("select 1 from memberships where user_id = $1::uuid and scope = 'company' and scope_id = $2::uuid")
        .bind(&u.id)
        .bind(cx.co())
        .fetch_optional(cx.db())
        .await?;
    if had.is_some() {
        return Err(bad(format!("{email} is already in this company")));
    }
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, $3)")
        .bind(&u.id)
        .bind(cx.co())
        .bind(role)
        .execute(cx.db())
        .await?;
    let t = gtm_auth::own::token(32);
    sqlx::query("insert into login_links (token_hash, email, next, expires_at) values ($1, $2, '/agent', now() + interval '7 days')")
        .bind(gtm_auth::own::sha(&t))
        .bind(&email)
        .execute(cx.db())
        .await?;
    let origin = super::super::own_signin::link_origin(cx.h)?;
    let link = format!("{origin}/auth/local/link?token={t}");
    let company: Option<String> =
        sqlx::query_scalar("select name from workspaces where id = $1::uuid")
            .bind(cx.co())
            .fetch_optional(cx.db())
            .await?;
    let company = company.unwrap_or_else(|| "your company".into());
    let by = cx.who();
    let sent = crate::mail::send_invite(cx.db(), cx.co(), &email, &link, &company, &by).await;
    Ok(match sent {
        Ok(()) => json!({ "ok": true, "emailed": true }),
        Err(note) => json!({ "ok": true, "emailed": false, "link": link, "note": note }),
    })
}

async fn owners_left(cx: &Cx<'_>, except: &str) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("select count(*) from memberships where scope = 'company' and scope_id = $1::uuid and role = 'owner' and user_id <> $2::uuid")
        .bind(cx.co())
        .bind(except)
        .fetch_one(cx.db())
        .await
}

async fn set_role(cx: &Cx<'_>, b: &Value) -> AR {
    let user = sv(g(b, "userId"));
    let Some(role) = g(b, "role")
        .as_str()
        .filter(|r| ["owner", "editor", "viewer"].contains(r))
    else {
        return Err(bad("Pick Owner, Editor or Viewer"));
    };
    let cur: Option<String> = sqlx::query_scalar("select role from memberships where user_id = $1::uuid and scope = 'company' and scope_id = $2::uuid")
        .bind(&user)
        .bind(cx.co())
        .fetch_optional(cx.db())
        .await?;
    let Some(cur) = cur else {
        return Err(bad("They're not in this company"));
    };
    if cur == "owner" && role != "owner" && owners_left(cx, &user).await? == 0 {
        return Err(bad(
            "Keep at least one owner · make someone else an owner first",
        ));
    }
    sqlx::query("update memberships set role = $3 where user_id = $1::uuid and scope = 'company' and scope_id = $2::uuid")
        .bind(&user)
        .bind(cx.co())
        .bind(role)
        .execute(cx.db())
        .await?;
    Ok(json!({ "ok": true, "role": role }))
}

async fn remove_member(cx: &Cx<'_>, b: &Value) -> AR {
    let user = sv(g(b, "userId"));
    let cur = sqlx::query("select m.role, u.email from memberships m join users u on u.id = m.user_id where m.user_id = $1::uuid and m.scope = 'company' and m.scope_id = $2::uuid")
        .bind(&user)
        .bind(cx.co())
        .fetch_optional(cx.db())
        .await?;
    let Some(cur) = cur else {
        return Err(bad("They're not in this company"));
    };
    let (role, email): (String, String) = (cur.get("role"), cur.get("email"));
    if role == "owner" && owners_left(cx, &user).await? == 0 {
        return Err(bad(
            "Keep at least one owner · make someone else an owner first",
        ));
    }
    sqlx::query("delete from memberships where user_id = $1::uuid and scope = 'company' and scope_id = $2::uuid")
        .bind(&user)
        .bind(cx.co())
        .execute(cx.db())
        .await?;
    // An unused join link stops working.
    let _ = sqlx::query("update login_links set expires_at = now() where email = $1 and expires_at > now() and used_at is null")
        .bind(&email)
        .execute(cx.db())
        .await;
    Ok(json!({ "ok": true, "removed": email }))
}

async fn read_competitors(cx: &Cx<'_>, b: &Value) -> AR {
    let domains: Option<Vec<String>> = g(b, "domains")
        .as_array()
        .map(|a| a.iter().take(50).map(js::string).collect());
    let n: i64 = match &domains {
        Some(d) => sqlx::query_scalar(
            "select count(*) from wh.competitors where company_id = $1::uuid and domain = any($2)",
        )
        .bind(cx.co())
        .bind(d)
        .fetch_one(cx.db())
        .await?,
        None => {
            sqlx::query_scalar(
                "select count(*) from wh.competitors where company_id = $1::uuid and watch",
            )
            .bind(cx.co())
            .fetch_one(cx.db())
            .await?
        }
    };
    if n == 0 {
        return Err(bad("Add a competitor first, then we'll check them."));
    }
    let input = domains.map_or_else(|| json!({}), |d| json!({ "domains": d }));
    enqueue(
        cx.db(),
        cx.co(),
        "search.readCompetitors",
        &input,
        Opts {
            user_id: cx.user_id(),
            ..Default::default()
        },
    )
    .await?;
    let live = std::env::var("PROVIDERS_LIVE")
        .unwrap_or_default()
        .split(',')
        .any(|x| x.trim() == "data")
        && std::env::var("PAID_CALLS_APPROVED").as_deref() == Ok("yes");
    let ready = if live {
        format!("about {} min", std::cmp::max(1, (n + 1) / 2))
    } else {
        "under a minute".into()
    };
    Ok(json!({ "reading": n, "readyIn": ready }))
}

const LOCKED: &str = "Your GTM Engineers team set this one · ask them to change it";

/// Save the editor's value; the next run in the company's time zone.
async fn update(cx: &Cx<'_>, id: &str, v: &Value) -> Result<Option<String>, AErr> {
    let r = sqlx::query("select * from agent_schedules where company_id = $1::uuid and id = $2")
        .bind(cx.co())
        .bind(id)
        .fetch_optional(cx.db())
        .await?
        .ok_or_else(|| bad("No such schedule"))?;
    if r.get::<bool, _>("locked") {
        return Err(bad(LOCKED));
    }
    if v.is_null() {
        return Err(AErr::Other(
            "Cannot read properties of undefined (reading 'frequency')".into(),
        ));
    }
    static TIME: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^[0-2]\d:[0-5]\d$").expect("re"));
    if !TIME.is_match(g(v, "time").as_str().unwrap_or("")) {
        return Err(bad("That timing isn't valid"));
    }
    let on = js::truthy(g(v, "on"));
    // The one reading of a repeat (b/repeat.rs), so the editor, the plan card and the worker mean the same thing.
    let v = &gtm_areas::b::repeat::check(v).map_err(|_| bad("That timing isn't valid"))?;
    let had = from_row(&r);
    let tz = had.tz.clone();
    // Every two weeks (or every N of anything), a new time or switched back on: its weeks stay (stepped from the run it
    // had due).
    let now = chrono::Utc::now().timestamp_millis();
    let kept: Option<i64> = gtm_areas::b::repeat::same_count(&value_of(&had), v)
        .then_some(had.next_at)
        .flatten()
        .map(gtm_areas::b::js_ms);
    let next = if on {
        Some(
            match kept {
                Some(anchor) => on_cycle(v, anchor, now, &tz),
                None => next_run(v, now, &tz),
            }
            .ok_or_else(|| AErr::Other("No next run".into()))?,
        )
    } else {
        None
    };
    let next_at = next.and_then(chrono::DateTime::from_timestamp_millis);
    let (f, weekday, month_day, time, rule) = columns(v);
    sqlx::query("update agent_schedules set frequency = $3, weekday = $4, month_day = $5, time = $6, enabled = $7, next_at = $8, updated_by = $9::uuid, rule = $10::jsonb, updated_at = now() where company_id = $1::uuid and id = $2")
        .bind(cx.co())
        .bind(id)
        .bind(f)
        .bind(weekday)
        .bind(month_day)
        .bind(time)
        .bind(on)
        .bind(next_at)
        .bind(cx.user_id())
        .bind(rule)
        .execute(cx.db())
        .await?;
    // A plan's schedule changed in Work: the plan says the same, so its card and the next plan edit agree with it.
    if let Some(plan) = id.strip_prefix("plan:") {
        sqlx::query("update goal_plans set repeat = $3::jsonb, updated_at = now() where company_id = $1::uuid and id::text = $2 and repeat is distinct from $3::jsonb")
            .bind(cx.co())
            .bind(plan)
            .bind(v.to_string())
            .execute(cx.db())
            .await?;
    }
    Ok(next.map(iso_ms))
}

/// Skip the next run; undo puts it back to the regular time.
async fn skip_next(cx: &Cx<'_>, id: &str, undo: bool) -> Result<Option<String>, AErr> {
    let r = sqlx::query("select * from agent_schedules where company_id = $1::uuid and id = $2")
        .bind(cx.co())
        .bind(id)
        .fetch_optional(cx.db())
        .await?
        .ok_or_else(|| bad("No such schedule"))?;
    if r.get::<bool, _>("locked") {
        return Err(bad(LOCKED));
    }
    let next_at: Option<chrono::DateTime<chrono::Utc>> = r.get("next_at");
    let (true, Some(at)) = (r.get::<bool, _>("enabled"), next_at) else {
        return Err(bad("It's off · nothing to skip"));
    };
    let v = value_of(&from_row(&r));
    let tz: String = r.get("tz");
    let after = if undo {
        chrono::Utc::now().timestamp_millis()
    } else {
        gtm_areas::b::js_ms(at) + 60_000
    };
    // Every two weeks steps from the run that was due (skip: 14 days on; undo: back to its slot); others as before.
    let next = on_cycle(&v, gtm_areas::b::js_ms(at), after, &tz)
        .ok_or_else(|| AErr::Other("No next run".into()))?;
    let next_at = chrono::DateTime::from_timestamp_millis(next);
    sqlx::query("update agent_schedules set next_at = $3, updated_at = now() where company_id = $1::uuid and id = $2")
        .bind(cx.co())
        .bind(id)
        .bind(next_at)
        .execute(cx.db())
        .await?;
    Ok(Some(iso_ms(next)))
}
