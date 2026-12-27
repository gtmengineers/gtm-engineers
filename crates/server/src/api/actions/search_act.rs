//! Search's engine on the server (the app's `pipeline/b/search-engine.ts`): the chat, setup, plan board, page review
//! and publishing steps (`search.act`) and the engine's job clock (`b_search_tick`, woken by `wake_busy` every minute),
//! run on each company's saved workspace (company_state, key "search"). The steps themselves are
//! `gtm_areas::b::search_act`; this file loads, starts the jobs a step asked for, saves and queues the clock.
use super::{AErr, AR, Cx, bad};
use crate::api::Api;
use gtm_areas::b::search_act::{self as engine, Crash};
use gtm_areas::search::{Ctx, jobs};
use gtm_areas::toolkit::js;
use gtm_db::PgPool;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// One run at a time in this process (as the app's `serial`): a step and the clock never interleave on a workspace.
static ONE: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(|| tokio::sync::Mutex::new(()));
/// Who a job the engine starts on its own is held against: the last person who acted on Search, else the owner.
static LAST_USER: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);

const OUTLINE_REFUSED: &str =
    "The outline hasn't been approved yet. Approve it before the writing starts.";

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// `search.act`: one of the engine's steps by name, its new ids made from `seed` (so the tab's quick copy agrees).
pub async fn act(cx: &Cx<'_>, b: &Value) -> AR {
    let name = match &b["name"] {
        Value::Null => String::new(),
        v => js::string(v),
    };
    let args: Vec<Value> = b["args"].as_array().cloned().unwrap_or_default();
    let seed = match b["seed"].as_str() {
        Some(s) => s.to_owned(),
        None => random_seed(),
    };
    if !engine::STEPS.contains(&name.as_str()) {
        return Err(bad(format!("No Search step called {name}")));
    }
    let ok_seed = (4..=16).contains(&seed.len())
        && seed
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    if !ok_seed {
        return Err(bad("Bad seed"));
    }
    let company = cx.co().to_owned();
    if let Some(u) = cx.user_id()
        && let Ok(mut m) = LAST_USER.lock()
    {
        m.insert(company.clone(), u.to_owned());
    }
    // Past the first 10, a competitor is added at the monthly cost the person saw (nothing extra without a yes).
    if name == "addCompetitor"
        && let Some(agreed) = args.get(1).and_then(Value::as_f64)
        && load(&cx.api.db, &company).await?["competitors"]
            .as_array()
            .map_or(0, |l| l.iter().filter(|c| js::truthy(&c["on"])).count())
            >= gtm_areas::b::search::COMPETITOR_ASK
    {
        let (now, next) =
            gtm_areas::schedules::cards::competitor_month(&cx.api.db, &company).await?;
        if next > now && agreed + 0.01 < next {
            return Ok(json!({ "result": format!(
                "One more takes your checks to about ${next:.2} a month (now ${now:.2}). Close this and add it again to agree"
            ) }));
        }
    }
    // The competitor read is asked for here (the app's step sent it to an address only a browser can reach); its job
    // key makes it one read with the tab's own request.
    let read = if name == "readCompetitorsLive" {
        let domains = args.first().cloned().unwrap_or(Value::Null);
        Some(
            gtm_areas::search::routes::competitors_post(
                &cx.api.search,
                &company,
                &cx.s.user.email,
                &json!({ "domains": domains }),
            )
            .await,
        )
    } else {
        None
    };
    let result = with_state(cx.api, &company, Some(&seed), true, |e, s| {
        e.read = read;
        engine::act(e, s, &name, &args)
    })
    .await?;
    Ok(if result.is_null() {
        json!({})
    } else {
        json!({ "result": result })
    })
}

fn random_seed() -> String {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).expect("the system random number source failed");
    let mut x = u64::from_le_bytes(b);
    (0..8)
        .map(|_| {
            let c = char::from_digit((x % 36) as u32, 36).unwrap_or('0');
            x /= 36;
            c
        })
        .collect()
}

async fn load(db: &PgPool, company: &str) -> Result<Value, sqlx::Error> {
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'search'",
    )
    .bind(company)
    .fetch_optional(db)
    .await?;
    Ok(engine::with_initial(&doc.unwrap_or(Value::Null)))
}

/// `withState`: load, run, start the jobs asked for, save (screens told), queue the clock. A step that crashes saves
/// nothing (the app's 500). The row stays locked from the read to the save, so a write from anywhere else (an AI's tool
/// call, another window's save) waits its turn and is never written over. Articles the chat kept the old way are in it
/// as pages.
pub(crate) async fn with_state(
    api: &Api,
    company: &str,
    seed: Option<&str>,
    queue: bool,
    f: impl FnOnce(&mut engine::Cx, &mut Value) -> Result<Value, Crash>,
) -> Result<Value, AErr> {
    let _one = ONE.lock().await;
    let old = gtm_areas::b::search::old_plan(&api.db, company).await?;
    // On a connection of its own, never one of the shared pool's: starting the jobs asked for takes one from there.
    let own = gtm_db::beside(&api.db, 1);
    let mut tx = own.begin().await?;
    // Asked for by a chat's tool call: only while that answer still runs.
    gtm_areas::b::runs::owned_in(&mut tx).await?;
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'search' for update",
    )
    .bind(company)
    .fetch_optional(&mut *tx)
    .await?;
    let mut s = engine::with_initial(&doc.unwrap_or(Value::Null));
    engine::article::with_old_plan(&mut s, &old);
    let cards = super::articles::card_facts(&s);
    let mut e = engine::Cx::new(now_ms(), engine::local_zone, seed);
    let result = f(&mut e, &mut s).map_err(|c| {
        eprintln!("search step: {}", c.0);
        AErr::Other(c.0)
    })?;
    start_asked(api, company, &mut e, &mut s).await?;
    save_in(&mut tx, company, &s).await?;
    tx.commit().await?;
    if super::articles::card_facts(&s) != cards {
        super::articles::sync_cards(&api.db, company, &s).await?;
    }
    if queue {
        schedule_tick(&api.db, company, &s).await?;
    }
    Ok(result)
}

async fn user_for(db: &PgPool, company: &str) -> Result<String, sqlx::Error> {
    if let Some(u) = LAST_USER.lock().ok().and_then(|m| m.get(company).cloned()) {
        return Ok(u);
    }
    let u: Option<String> = sqlx::query_scalar("select user_id::text from members where workspace_id::text = $1 and role = 'owner' and user_id is not null limit 1")
        .bind(company)
        .fetch_optional(db)
        .await?;
    Ok(u.unwrap_or_default())
}

/// `startAsked`: the jobs the run asked for, started (credits held) before the state is saved.
async fn start_asked(
    api: &Api,
    company: &str,
    e: &mut engine::Cx,
    s: &mut Value,
) -> Result<(), sqlx::Error> {
    let asked = std::mem::take(&mut e.starts);
    if asked.is_empty() {
        return Ok(());
    }
    let ctx = Ctx::new(company, &user_for(&api.db, company).await?);
    for a in asked {
        let (mut id, mut error) = (String::new(), String::new());
        if a.kind == "draft" && outline_waiting(s, &a.r) {
            error = OUTLINE_REFUSED.into();
        } else {
            match jobs::create_job(&api.search, &ctx, &a.kind, &a.r, &a.input).await {
                Ok((j, _)) => id = j,
                Err(err) => {
                    eprintln!("search job create {} {err:?}", a.kind);
                    error = "Couldn't start that. Try again in a minute.".into();
                }
            }
        }
        if !s["jobs"].is_object() {
            s["jobs"] = json!({});
        }
        if id.is_empty() {
            if let Some(m) = s["jobs"].as_object_mut() {
                m.shift_remove(&a.k);
            }
            engine::job_failed(e, s, &a.kind, &a.r, &error);
        } else {
            s["jobs"][&a.k] = json!({ "id": id, "kind": a.kind, "ref": a.r, "at": now_ms() });
        }
    }
    Ok(())
}

/// `checkJobGate` for a draft (lib/server/review-gate.ts): its outline is there and not approved, with the check on.
fn outline_waiting(s: &Value, page: &str) -> bool {
    let Some(p) = s["pages"]
        .as_array()
        .and_then(|ps| ps.iter().find(|p| p["id"].as_str() == Some(page)))
    else {
        return false;
    };
    s["checks"]["outline"] != false && js::truthy(&p["outline"]) && p["briefOk"] != true
}

async fn save_in(tx: &mut sqlx::PgConnection, company: &str, s: &Value) -> Result<(), sqlx::Error> {
    sqlx::query("insert into company_state (company_id, key, doc, version, updated_at) values ($1, 'search', $2, 1, now()) on conflict (company_id, key) do update set doc = excluded.doc, version = company_state.version + 1, updated_at = now()")
        .bind(company)
        .bind(s)
        .execute(&mut *tx)
        .await?;
    sqlx::query("select pipeline.notify_views($1::uuid, array['search.workspace', 'search.plan'])")
        .bind(company)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// `scheduleTick`: work due within a minute starts the clock now; later work waits in the queue. One clock job per
/// company (job key `search-tick:<company>`) in Rust's queue (as b_run); a clock already queued keeps its time
/// (graphile's preserve_run_at).
async fn schedule_tick(db: &PgPool, company: &str, s: &Value) -> Result<(), sqlx::Error> {
    let now = now_ms();
    let Some(due) = engine::next_due(s, now) else {
        return Ok(());
    };
    let soon = due - now < 60_000;
    let mut tx = db.begin().await?;
    sqlx::query("update pipeline.job_queue set key = null where key = 'search-tick:' || $1 and locked_at is not null")
        .bind(company)
        .execute(&mut *tx)
        .await?;
    sqlx::query("insert into pipeline.job_queue (task, payload, key, run_at, max_attempts) values ('b_search_tick', jsonb_build_object('company', $1::text), 'search-tick:' || $1, case when $3 then now() else to_timestamp($2::double precision / 1000) end, 1)
                 on conflict (key) do update set payload = excluded.payload, max_attempts = 1, attempts = 0, last_error = null, updated_at = now()")
        .bind(company)
        .bind(due as f64)
        .bind(soon)
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}

/// `tick(company)`: the engine's clock for one company. Runs while it has work due within a minute (at most 20 s in a
/// worker slot), then leaves the rest to the queue.
pub async fn tick(api: &Api, company: &str) -> Result<(), String> {
    let until = now_ms() + 20_000;
    while now_ms() < until {
        let doc = load(&api.db, company).await.map_err(|e| e.to_string())?;
        if let Err(AErr::Bad(m) | AErr::Other(m)) =
            super::articles::give_back(api, company, &doc).await
        {
            return Err(m);
        }
        let ids: Vec<String> = doc["jobs"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .filter_map(|j| {
                j["id"]
                    .as_str()
                    .filter(|x| !x.is_empty())
                    .map(str::to_owned)
            })
            .collect();
        let res = jobs::get_jobs(&api.search, company, &ids)
            .await
            .map_err(|e| e.to_string())?;
        let mut after = Value::Null;
        with_state(api, company, None, false, |e, s| {
            engine::tick(e, s, &res)?;
            after = s.clone();
            Ok(Value::Null)
        })
        .await
        .map_err(|e| match e {
            AErr::Bad(m) | AErr::Other(m) => m,
            AErr::Session(_) => "session".into(),
        })?;
        let Some(due) = engine::next_due(&after, now_ms()) else {
            return Ok(());
        };
        if due - now_ms() >= 60_000 {
            return schedule_tick(&api.db, company, &after)
                .await
                .map_err(|e| e.to_string());
        }
        let wait = (due - now_ms() + 50).max(50);
        tokio::time::sleep(std::time::Duration::from_millis(wait as u64)).await;
    }
    let doc = load(&api.db, company).await.map_err(|e| e.to_string())?;
    schedule_tick(&api.db, company, &doc)
        .await
        .map_err(|e| e.to_string())
}

/// `wakeBusy`: every minute (b_tick), a company with Search work in flight whose clock isn't running gets it back. A
/// clock cut off by a restart keeps its lock, so a lock older than two minutes doesn't count.
pub async fn wake_busy(db: &PgPool) -> Result<usize, sqlx::Error> {
    let rows: Vec<String> = sqlx::query_scalar("select company_id::text from company_state where key = 'search' and (coalesce(doc->'jobs', '{}'::jsonb) <> '{}'::jsonb or doc->'pages' @> '[{\"state\":\"researching\"}]' or doc->'pages' @> '[{\"state\":\"writing\"}]' or doc->'pages' @> '[{\"state\":\"changes\"}]')")
        .fetch_all(db)
        .await?;
    let live_sql = "select 1 from pipeline.job_queue where key in ('search-tick:' || $1, 'search-wake:' || $1) and attempts < max_attempts and (locked_at is null or locked_at > now() - interval '2 minutes') limit 1";
    let mut n = 0;
    for c in rows {
        let live: Option<i32> = sqlx::query_scalar(live_sql)
            .bind(&c)
            .fetch_optional(db)
            .await?;
        if live.is_some() {
            continue;
        }
        let job = gtm_jobs::NewJob::new("b_search_tick", json!({ "company": c }))
            .key(format!("search-wake:{c}"))
            .max_attempts(1);
        gtm_jobs::add(db, job).await?;
        n += 1;
    }
    Ok(n)
}
