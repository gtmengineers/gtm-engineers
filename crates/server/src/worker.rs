//! `gtm-server worker`: the background worker (Node: `pipeline/worker.ts`). Runs the tasks Rust owns, the schedules
//! for them, and keeps the Node → Rust hand-over trigger installed. Stops cleanly on Ctrl-C / SIGTERM: running jobs
//! get 25 s to finish, then go back to the queue.

use gtm_jobs::{Job, Runner, Tasks, cron};
use std::time::Duration;

/// Tasks that send, post, change an ad account or pay for data: when the app quits, one that is running gets up to
/// `gtm_jobs::HOLD` to finish, so nothing goes out (or is paid for) without being written down. The rest is handed back
/// after a second and carries on at the next start.
const OUTWARD: &[&str] = &[
    "run_cell",
    "social_publish",
    "tick_plays",
    "abm_plays",
    "abm_runner_tick",
    "ad_buyer_tick",
    "ad_writes_tick",
    "capi_tick",
    "lp_form_crm",
    "outbound_reminders",
    "outbound_rules",
];

/// Every task Rust can run. A task runs here only once `contracts/tasks.csv` gives it to Rust (or it isn't listed).
fn tasks(db: &gtm_db::PgPool) -> Tasks {
    // Table cells (run_cell), with a finished play run's write-back and destinations before its report.
    let out = std::sync::Arc::new(gtm_areas::plays::destinations::Live::from_env(db.clone()));
    let finish: gtm_engine::executor::OnFinish = std::sync::Arc::new(move |db, table| {
        let out = out.clone();
        Box::pin(async move {
            gtm_areas::plays::engine::finish_play_run(&db, out.as_ref(), &table)
                .await
                .unwrap_or_else(|e| {
                    eprintln!("play run finish failed for table {table}: {e}");
                    None
                })
        })
    });
    let mut t = crate::engine_from_env(db.clone())
        .with_finish(finish)
        .tasks();
    let d = db.clone();
    let waiting_out =
        std::sync::Arc::new(gtm_areas::plays::destinations::Live::from_env(db.clone()));
    t.add("tick_plays", Duration::from_secs(120), move |_: Job| {
        let d = d.clone();
        let out = waiting_out.clone();
        async move {
            // Rows that waited for Slack or a CRM go once it's connected (the app's deliverWaiting).
            if let Err(e) = gtm_areas::plays::engine::deliver_waiting(&d, out.as_ref()).await {
                eprintln!("waiting rows: {e}");
            }
            gtm_areas::plays::engine::tick_plays(&d, chrono::Utc::now())
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
    let d = db.clone();
    t.add("minute_tick", Duration::from_secs(55), move |_: Job| {
        let d = d.clone();
        async move {
            gtm_areas::platform::minute_tick(&d)
                .await
                .map_err(|e| e.to_string())?;
            // Cells a stopped worker left half-done, and long work a restart interrupted (AI writing, pictures), carry
            // on here (Node ops/minute.ts "stuck cells", "durable jobs").
            match gtm_engine::runs::requeue_stuck(&d, 10).await {
                Ok(n) if n > 0 => eprintln!("Stuck cells queued again: {n}"),
                Ok(_) => {}
                Err(e) => eprintln!("stuck cells: {e}"),
            }
            match gtm_areas::durable::resume(&d).await {
                Ok(n) if n > 0 => eprintln!("Jobs carried on after a restart: {n}"),
                Ok(_) => {}
                Err(e) => eprintln!("durable jobs: {e}"),
            }
            if chrono::Timelike::minute(&chrono::Utc::now()) == 7 {
                let _ = gtm_areas::durable::sweep(&d).await;
            }
            // Search jobs nothing is left to run, holds nobody resumed, AI follow-ups left writing.
            let n = gtm_areas::recovery::sweep(&d).await;
            if n > 0 {
                eprintln!("Interrupted work ended or carried on: {n}");
            }
            Ok(())
        }
    });
    // The runners that carry durable jobs on after a restart.
    gtm_areas::durable::define(
        "video",
        gtm_areas::video::runner(gtm_areas::video::Video::from_env(db.clone())),
    );
    gtm_areas::durable::define(
        "write",
        gtm_areas::write::format::write_runner(
            gtm_areas::social::Social::from_env(db.clone()).ai,
            db.clone(),
        ),
    );
    gtm_areas::durable::define(
        "infographic",
        gtm_areas::infographics::engine::infographic_runner(gtm_areas::infographics::Ig::from_env(
            db.clone(),
        )),
    );
    {
        use gtm_areas::durable::define;
        let ads = gtm_areas::ads::engine::Ads::from_env(db.clone());
        let gads = gtm_areas::gads::Gads::from_env(db.clone());
        let lp = gtm_areas::abm_lp::Lp::from_env(db.clone());
        let social = gtm_areas::social::Social::from_env(db.clone());
        define("ad", gtm_areas::gads::make::ad_runner(gads, ads.clone()));
        define(
            "creative_render",
            gtm_areas::ads::engine::render_runner(ads.clone()),
        );
        define("creative_edit", gtm_areas::ads::engine::edit_runner(ads));
        define(
            "talking_points",
            gtm_areas::social::talking::points_runner(social),
        );
        define("lp_make", gtm_areas::abm_lp::make::make_runner(lp.clone()));
        define(
            "lp_write_versions",
            gtm_areas::abm_lp::pages::write_versions_runner(lp.clone()),
        );
        define(
            "lp_form_crm",
            gtm_areas::abm_lp::serve::form_crm_runner(lp.clone()),
        );
        define("lp_refresh", gtm_areas::abm_lp::refresh::refresh_runner(lp));
        // Site reads a restart interrupted: the paid read (and its competitor-only re-run) and the first-open read.
        define(
            gtm_areas::site::reader::JOB_KIND,
            gtm_areas::site::reader::runner(gtm_areas::competitors::Comp::from_env(db.clone())),
        );
        define(
            gtm_areas::b::site_first::JOB,
            gtm_areas::b::site_first::runner(db.clone(), gtm_areas::b::site_first::live_deps_for()),
        );
    }
    // Meta: queued ad changes, one per company per minute; CRM results to Meta every 10 minutes; the media buyer's
    // suggestions hourly.
    let meta = gtm_areas::meta::publish::Meta::from_env(db.clone());
    let m = meta.clone();
    t.add("ad_writes_tick", Duration::from_secs(55), move |_: Job| {
        let m = m.clone();
        async move {
            let r = m.tick().await.map_err(|e| e.message)?;
            let n = |k: &str| r[k].as_i64().unwrap_or(0);
            if n("done") + n("failed") + n("waiting") > 0 {
                eprintln!(
                    "Ad changes: {} done, {} failed, {} waiting on Meta",
                    n("done"),
                    n("failed"),
                    n("waiting")
                );
            }
            Ok(())
        }
    });
    let m = meta.clone();
    t.add("capi_tick", Duration::from_secs(300), move |_: Job| {
        let m = m.clone();
        async move {
            let n = gtm_areas::meta::capi::tick(&m)
                .await
                .map_err(|e| e.message)?;
            if n > 0 {
                eprintln!("Conversions sent to Meta: {n}");
            }
            Ok(())
        }
    });
    let m = meta;
    t.add("ad_buyer_tick", Duration::from_secs(600), move |_: Job| {
        let m = m.clone();
        async move {
            let n = gtm_areas::meta::buyer::tick(&m)
                .await
                .map_err(|e| e.message)?;
            if n > 0 {
                eprintln!("Media buyer: {n} suggestions");
            }
            Ok(())
        }
    });
    // LinkedIn posts whose time has come (queued by minute_tick when one is due).
    let social = gtm_areas::social::Social::from_env(db.clone());
    t.add("social_publish", Duration::from_secs(300), move |_: Job| {
        let s = social.clone();
        async move {
            gtm_areas::social::publish::tick_publish(&s)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
    // PR & Media (5.5): digests scanned, answers and pitches drafted on the company's AI, the daily angles and sweep,
    // weekly coverage and guest-post links. Payload: id, userId (default "system"), companyId.
    let pr = gtm_areas::pr::Pr::from_env(db.clone());
    for name in gtm_areas::pr::jobs::TASKS {
        let pr = pr.clone();
        t.add(name, Duration::from_secs(600), move |j: Job| {
            let pr = pr.clone();
            async move { gtm_areas::pr::jobs::run_task(&pr, name, &j.payload).await }
        });
    }
    // Search & AI answers: one search job ({id}), the Monday rank / AI answer checks, and Run now for one company.
    let search = gtm_areas::search::Search::from_env(db.clone());
    let s = search.clone();
    t.add("search_job", Duration::from_secs(600), move |j: Job| {
        let s = s.clone();
        async move {
            let id = j.payload["id"].as_str().unwrap_or("").to_owned();
            // Inside the queue's own 10 minutes, so a last try that runs out of time ends the job visibly (failed,
            // hold refunded) instead of leaving it running for good.
            let run = gtm_areas::search::jobs::run_job(&s, &id);
            match tokio::time::timeout(Duration::from_secs(570), run).await {
                Ok(()) => Ok(()),
                Err(_) if j.is_final() => {
                    let _ = gtm_areas::search::jobs::give_up(
                        &s.db,
                        &id,
                        gtm_areas::search::jobs::STRANDED,
                    )
                    .await;
                    Ok(())
                }
                Err(_) => Err("took too long".into()),
            }
        }
    });
    for (task, kind) in [("weekly_ranks", "ranks"), ("weekly_ai", "ai")] {
        let s = search.clone();
        t.add(task, Duration::from_secs(3600), move |_: Job| {
            let s = s.clone();
            async move {
                gtm_areas::search::weekly::run_weekly(&s, kind, None, None, None)
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            }
        });
    }
    let s = search;
    t.add("weekly_run", Duration::from_secs(3600), move |j: Job| {
        let s = s.clone();
        async move {
            let p = &j.payload;
            let company = p["companyId"].as_str().unwrap_or("").to_owned();
            if company.is_empty() {
                return Ok(());
            }
            let kind = if p["kind"] == "ranks" { "ranks" } else { "ai" };
            let user = p["userId"]
                .as_str()
                .filter(|u| !u.is_empty())
                .map(str::to_owned);
            gtm_areas::search::weekly::run_weekly(&s, kind, Some(&company), user.as_deref(), None)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
    // ABM: LinkedIn results daily (ad signals), and the flow run every 5 minutes or after a save (kick).
    let li = gtm_areas::abm_linkedin::Li::from_env(db.clone());
    let l = li.clone();
    t.add("abm_ads_sync", Duration::from_secs(1800), move |j: Job| {
        let l = l.clone();
        async move {
            let co = j.payload["companyId"].as_str().map(str::to_owned);
            l.sync_all(co.as_deref())
                .await
                .map(|_| ())
                .map_err(|e| e.message())
        }
    });
    let mail = gtm_areas::abm_flow::mail::Mail::from_env(db.clone());
    let files = gtm_files::Store::from_env();
    let composio = gtm_connections::composio::Client::base_from_env();
    let outside = std::sync::Arc::new(gtm_areas::abm_flow::outside::Live::from_env(db.clone()));
    let signals = std::sync::Arc::new(gtm_areas::abm_flow::signals::LiveIo::from_env(db.clone()));
    let blocks = std::sync::Arc::new(gtm_areas::abm_flow::blocks::LiveBlocks::from_env(
        db.clone(),
    ));
    t.add("abm_flow_sync", Duration::from_secs(600), move |j: Job| {
        let (li, mail, files, composio, outside, signals, blocks) = (
            li.clone(),
            mail.clone(),
            files.clone(),
            composio.clone(),
            outside.clone(),
            signals.clone(),
            blocks.clone(),
        );
        async move {
            let s = gtm_areas::abm_flow::sync::Sync {
                li: &li,
                mail: &mail,
                store: &files,
                composio: &composio,
                outside: outside.as_ref(),
                signals: signals.as_ref(),
                blocks: blocks.as_ref(),
            };
            let co = j.payload["companyId"].as_str().map(str::to_owned);
            s.sync_all(co.as_deref())
                .await
                .map(|_| ())
                .map_err(|e| e.message())
        }
    });
    // A brand change rebuilds every live landing page's snapshot (Node `abm-lp/brand-hook.ts`; queued by the
    // workspace save in api/state.rs with { companyId }).
    let lp = gtm_areas::abm_lp::Lp::from_env(db.clone());
    t.add(
        "lp_brand_rebuild",
        Duration::from_secs(300),
        move |job: Job| {
            let lp = lp.clone();
            async move {
                let co = job.payload["companyId"].as_str().unwrap_or("").to_owned();
                if co.is_empty() {
                    return Ok(());
                }
                gtm_areas::abm_lp::snapshot::recompile_company(&lp, &co)
                    .await
                    .map_err(|e| e.message)
            }
        },
    );
    // ABM plays: what new signals start, the drafts, the nightly score, visitor-ID products hourly, weekly account
    // signals, and 1:1 programs every 15 minutes.
    let abm = gtm_areas::abm::ctx::Ctx::from_env(db.clone());
    let c = abm.clone();
    t.add("abm_plays", Duration::from_secs(600), move |j: Job| {
        let c = c.clone();
        async move {
            let co = j.payload["companyId"].as_str().unwrap_or("").to_owned();
            if co.is_empty() {
                return Ok(());
            }
            gtm_areas::abm::plays::evaluate(&c, &co)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
    let c = abm.clone();
    t.add("abm_draft", Duration::from_secs(600), move |j: Job| {
        let c = c.clone();
        async move {
            let id = j.payload["id"].as_str().unwrap_or("").to_owned();
            gtm_areas::abm::plays::run_draft(&c, &id)
                .await
                .map_err(|e| e.to_string())
        }
    });
    let d = db.clone();
    t.add("abm_score", Duration::from_secs(1800), move |_: Job| {
        let d = d.clone();
        async move {
            gtm_areas::abm::programs::recompute_all(&d)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
    let c = abm.clone();
    t.add(
        "abm_provider_sync",
        Duration::from_secs(1800),
        move |_: Job| {
            let c = c.clone();
            async move {
                gtm_areas::abm::providers::sync_all(&c)
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            }
        },
    );
    let c = abm.clone();
    t.add(
        "abm_signals_refresh",
        Duration::from_secs(3600),
        move |j: Job| {
            let c = c.clone();
            async move {
                let p = &j.payload;
                let r = match p["companyId"].as_str().filter(|s| !s.is_empty()) {
                    Some(co) => {
                        let user = p["userId"].as_str();
                        gtm_areas::abm::enrich::refresh_company(&c, co, user, false)
                            .await
                            .map(|_| ())
                    }
                    None => gtm_areas::abm::enrich::refresh_all(&c).await.map(|_| ()),
                };
                r.map_err(|e| e.to_string())
            }
        },
    );
    let c = abm;
    t.add("abm_programs", Duration::from_secs(900), move |_: Job| {
        let c = c.clone();
        async move {
            gtm_areas::abm::programs::tick_all(&c)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
    // Warehouse: one booked job per company + source ({companyId, source}),
    // and the daily partitions, Search Console roll-up and missing-job check.
    let wh = gtm_areas::wh::Wh::from_env(db.clone());
    t.add("wh_sync", Duration::from_secs(1800), move |j: Job| {
        let wh = wh.clone();
        async move {
            let s = |k: &str| j.payload[k].as_str().unwrap_or("").to_owned();
            wh.run_sync(&s("companyId"), &s("source"))
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
    let d = db.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            gtm_connections::usage::flush(&d).await;
        }
    });
    let d = db.clone();
    t.add("wh_daily", Duration::from_secs(1800), move |_: Job| {
        let d = d.clone();
        async move {
            gtm_areas::wh::sync::daily(&d)
                .await
                .map_err(|e| e.to_string())
        }
    });
    let d = db.clone();
    t.add("schedules_tick", Duration::from_secs(300), move |_: Job| {
        let d = d.clone();
        async move {
            let set = |k: &str| std::env::var(k).is_ok_and(|v| !v.is_empty());
            let env = gtm_areas::schedules::tick::Env {
                data_connected: Box::new(move |company| {
                    set("TREG_TOKEN")
                        || gtm_providers::has_saved_key(company)
                        || gtm_providers::sources::source_ready(company, None)
                }),
                email_ready: set("RESEND_API_KEY") || gtm_areas::b::mail::email_ready(&d).await,
            };
            let now = jiff::Timestamp::now().as_millisecond();
            gtm_areas::schedules::tick::tick(&d, now, &env)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
    // One company schedule now: due from the tick ({companyId, key, scheduled: true}) or Run now ({.., userId}).
    let cx = gtm_areas::schedules::run::Ctx {
        comp: gtm_areas::competitors::Comp::from_env(db.clone()),
        search: gtm_areas::search::Search::from_env(db.clone()),
        social: gtm_areas::social::Social::from_env(db.clone()),
        email_ready: std::env::var("RESEND_API_KEY").is_ok_and(|v| !v.is_empty()),
    };
    t.add("schedule_run", Duration::from_secs(3600), move |j: Job| {
        let cx = cx.clone();
        async move { gtm_areas::schedules::run::run_job(&cx, &j.payload).await }
    });
    // ABM's runner tick does nothing in Node either (its work moved to abm_flow_sync); taken so the job never waits.
    t.add("abm_runner_tick", Duration::from_secs(60), |_: Job| async {
        Ok(())
    });
    // Outbound tables: scheduled re-runs (hourly), scheduled sources (every 5 minutes), big Find imports.
    let d = db.clone();
    t.add("table_refresh", Duration::from_secs(600), move |_: Job| {
        let d = d.clone();
        async move {
            gtm_areas::outbound::tsched::schedule_tick(&d, chrono::Utc::now())
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
    let d = db.clone();
    t.add("table_sources", Duration::from_secs(300), move |_: Job| {
        let d = d.clone();
        async move {
            let data = gtm_areas::outbound::tbl::providers();
            gtm_areas::outbound::tableio::tick_sources(&d, data.as_ref(), chrono::Utc::now())
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
    let d = db.clone();
    t.add("find_import", Duration::from_secs(3600), move |j: Job| {
        let d = d.clone();
        async move {
            let p = &j.payload;
            let str_of =
                |v: &serde_json::Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
            let want = gtm_areas::toolkit::js::to_number(&p["want"]);
            let want = if want.is_finite() && want > 0. {
                want as usize
            } else {
                0
            };
            let data = gtm_areas::outbound::tbl::providers();
            gtm_areas::outbound::search::big_import(
                &d,
                data.as_ref(),
                &str_of(&p["ws"]),
                &str_of(&p["table_id"]),
                want,
            )
            .await
            .map_err(|e| e.to_string())
        }
    });
    competitor_tasks(&mut t, db);
    outbound_tasks(&mut t, db);
    chief_tasks(&mut t, db);
    let d = db.clone();
    t.add(
        "connections_refresh",
        Duration::from_secs(600),
        move |_: Job| {
            let d = d.clone();
            async move {
                let app =
                    std::env::var("APP_URL").unwrap_or_else(|_| "http://localhost:3300".into());
                let svc = gtm_connections::service::Service {
                    db: &d,
                    base: gtm_connections::composio::Client::base_from_env(),
                    app_url: app,
                    after: &gtm_areas::wh::link::Link { db: d.clone() },
                };
                svc.refresh_oldest(50)
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            }
        },
    );
    t
}

/// Outbound's writing, sending, inbox and meetings: the plan and emails on the company's AI (`outbound_write`
/// {what, plan_id}), the reply clock and backup poll, the daily rules, ramp and domain checks, booking reminders and
/// the sending tool's event poll.
/// The chat-first app's jobs (its pipeline/b/worker.ts): b_run runs one job by id; b_tick every minute queues the
/// schedules that are due.
fn chief_tasks(t: &mut Tasks, db: &gtm_db::PgPool) {
    let api = std::sync::Arc::new(crate::api::Api::from_env(db.clone()));
    let api_for_search = api.clone();
    // The longest run (background work) plus room to write its end; the run keeps its own cap.
    t.add(
        "b_run",
        gtm_areas::b::runs::WORK_CAP + Duration::from_secs(60),
        move |j: Job| {
            let api = api.clone();
            async move {
                let id = j.payload["id"].as_str().unwrap_or("").to_owned();
                crate::api::actions::runner::run_job(&api, &id).await
            }
        },
    );
    // An answer given from saved numbers while its tools were read again: a line in its chat when they changed.
    let api = api_for_search.clone();
    t.add(
        crate::api::actions::follow_up::TASK,
        Duration::from_secs(300),
        move |j: Job| {
            let api = api.clone();
            async move { crate::api::actions::follow_up::run(&api, &j.payload).await }
        },
    );
    let d = db.clone();
    let tick_api = api_for_search.clone();
    t.add("b_tick", Duration::from_secs(55), move |_: Job| {
        let d = d.clone();
        let api = tick_api.clone();
        async move {
            // The worker is alive (the health watch's heartbeat).
            if let Err(e) = gtm_areas::b::health::beat(&d, "worker", &serde_json::json!({})).await {
                eprintln!("[health] beat {e}");
            }
            let n = gtm_areas::b::schedules::tick(&d, chrono::Utc::now())
                .await
                .map_err(|e| e.to_string())?;
            if n > 0 {
                eprintln!("[schedules] queued {n}");
            }
            if let Err(e) = crate::api::actions::articles::adopt(&api).await {
                eprintln!("[search] articles {e}");
            }
            if let Err(e) = crate::api::actions::search_act::wake_busy(&d).await {
                eprintln!("[search] wake {e}");
            }
            // Chat memory: quiet chats get notes and a summary, long ones a rolling summary (AI calls: in the
            // background, one pass at a time).
            static MEMORY: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !MEMORY.swap(true, std::sync::atomic::Ordering::SeqCst) {
                let d = d.clone();
                tokio::spawn(async move {
                    let ai = gtm_areas::b::memory::company_ai(d.clone());
                    if let Err(e) = gtm_areas::b::memory::tick(&d, &*ai).await {
                        eprintln!("[memory] {e}");
                    }
                    MEMORY.store(false, std::sync::atomic::Ordering::SeqCst);
                });
            }
            Ok(())
        }
    });
    // Every 10 minutes: the health watch (alerts in Admin, ADMIN_EMAILS told when one opens or clears).
    let d = db.clone();
    t.add("b_health", Duration::from_secs(120), move |_: Job| {
        let d = d.clone();
        async move {
            let a = gtm_areas::b::health::run_b_watch(&d).await;
            if !a.is_empty() {
                let keys: Vec<&str> = a.iter().map(|x| x.key.as_str()).collect();
                eprintln!("[health] {} open: {}", a.len(), keys.join(", "));
            }
            Ok(())
        }
    });
    // Hourly at :25: page triggers not looked at for 6 hours get a check.
    let d = db.clone();
    t.add(
        "page_watch_tick",
        Duration::from_secs(300),
        move |_: Job| {
            let d = d.clone();
            async move {
                let n = gtm_areas::b::page_watch::page_watch_tick(&d)
                    .await
                    .map_err(|e| e.to_string())?;
                if n > 0 {
                    eprintln!("[pages] {n} checks queued");
                }
                Ok(())
            }
        },
    );
    // Every 30 minutes, and soon after a data sync: the agents look at the data already stored and post suggestions,
    // follow-ups and the morning brief. Database reads only: no provider or AI call, nothing that costs money. Before
    // that, free syncs are kept on for every company in use.
    let d = db.clone();
    t.add("suggest_tick", Duration::from_secs(600), move |_: Job| {
        let d = d.clone();
        async move {
            let cos = gtm_areas::b::suggest::active_companies(&d)
                .await
                .map_err(|e| e.to_string())?;
            // Fresh data first (free): every connected tool's sync on and booked, the free schedules on.
            if let Err(e) = gtm_areas::wh::sync::reconcile(&d).await {
                eprintln!("[fresh] {e}");
            }
            for co in &cos {
                if let Err(e) = gtm_areas::b::coworker::fresh(&d, co).await {
                    eprintln!("[fresh] {co}: {e}");
                }
            }
            for co in cos {
                match gtm_areas::b::suggest::run(&d, &co, chrono::Utc::now()).await {
                    Ok(p) if !p.failed.is_empty() => {
                        eprintln!("[suggest] {co}: {:?}", p.failed);
                    }
                    Ok(_) => {}
                    Err(e) => eprintln!("[suggest] {co}: {e}"),
                }
            }
            Ok(())
        }
    });
    // Their own posts: accounts due are read (once a day each), sent issues' numbers kept, and the weekly
    // look at what works, by their own AI.
    let api = api_for_search.clone();
    t.add("posts_tick", Duration::from_secs(1500), move |_: Job| {
        let api = api.clone();
        async move {
            crate::api::actions::posts::tick(&api).await;
            Ok(())
        }
    });
    let d = db.clone();
    t.add("suggest_run", Duration::from_secs(120), move |j: Job| {
        let d = d.clone();
        async move {
            let co = j.payload["company"].as_str().unwrap_or("").to_owned();
            if co.is_empty() {
                return Ok(());
            }
            gtm_areas::b::suggest::run(&d, &co, chrono::Utc::now())
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
    let sapi = api_for_search.clone();
    t.add("b_search_tick", Duration::from_secs(60), move |j: Job| {
        let api = sapi.clone();
        async move {
            let company = j.payload["company"].as_str().unwrap_or("").to_owned();
            crate::api::actions::search_act::tick(&api, &company).await
        }
    });
}

fn outbound_tasks(t: &mut Tasks, db: &gtm_db::PgPool) {
    use gtm_areas::outbound as ob;
    let err = |e: ob::Error| e.to_string();
    let d = db.clone();
    t.add(
        "outbound_write",
        Duration::from_secs(1800),
        move |j: Job| {
            let d = d.clone();
            async move {
                let plan = j.payload["plan_id"].as_str().unwrap_or("").to_owned();
                if j.payload["what"] == "plan" {
                    ob::campaign::build_plan(&d, &plan).await.map_err(err)
                } else {
                    ob::campaign::write_emails(&d, &plan, 40).await.map_err(err)
                }
            }
        },
    );
    let d = db.clone();
    t.add(
        "outbound_reply_clock",
        Duration::from_secs(120),
        move |_: Job| {
            let d = d.clone();
            async move {
                ob::replies::reply_clock(&d, chrono::Utc::now())
                    .await
                    .map(|_| ())
                    .map_err(err)
            }
        },
    );
    let d = db.clone();
    t.add(
        "outbound_reply_poll",
        Duration::from_secs(600),
        move |_: Job| {
            let d = d.clone();
            async move { ob::replies::poll_replies(&d).await.map(|_| ()).map_err(err) }
        },
    );
    let d = db.clone();
    t.add(
        "outbound_rules",
        Duration::from_secs(1800),
        move |_: Job| {
            let d = d.clone();
            async move {
                ob::rules::rules_tick(&d, chrono::Utc::now())
                    .await
                    .map(|_| ())
                    .map_err(err)
            }
        },
    );
    let d = db.clone();
    t.add("outbound_ramp", Duration::from_secs(1800), move |_: Job| {
        let d = d.clone();
        async move {
            ob::ramp::ramp_tick(&d, None, chrono::Utc::now())
                .await
                .map(|_| ())
                .map_err(err)
        }
    });
    let d = db.clone();
    t.add(
        "outbound_health",
        Duration::from_secs(1800),
        move |_: Job| {
            let d = d.clone();
            async move { ob::health::health_tick(&d).await.map_err(err) }
        },
    );
    let d = db.clone();
    t.add(
        "outbound_reminders",
        Duration::from_secs(300),
        move |_: Job| {
            let d = d.clone();
            async move {
                ob::bookings::reminders_tick(&d, chrono::Utc::now())
                    .await
                    .map(|_| ())
                    .map_err(err)
            }
        },
    );
    let d = db.clone();
    t.add("sender_poll", Duration::from_secs(600), move |_: Job| {
        let d = d.clone();
        async move {
            ob::sender::events::poll_sender_events(&d)
                .await
                .map(|_| ())
                .map_err(err)
        }
    });
}

pub async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    run_until(shutdown_signal()).await
}

/// The worker's state for the menu bar and the app: "running", "restarting" or "stopped".
pub fn health() -> &'static str {
    gtm_jobs::health()
}

/// Jobs running in this process now (the updater waits for none).
pub fn busy() -> usize {
    gtm_jobs::busy()
}

/// The worker, kept going: if it ends with an error before `stop` (the
/// database wasn't there yet, a start-up step failed), it starts again after 2 s doubling to a minute; `health` says
/// "restarting" meanwhile.
pub async fn supervise(
    stop: impl std::future::Future<Output = ()> + Send + 'static,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (tx, rx) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        stop.await;
        let _ = tx.send(true);
    });
    let mut backoff = Duration::from_secs(2);
    // After a restore nothing goes out until what may have gone out is held.
    if gtm_db::paused::on() {
        eprintln!("gtm worker: waiting, nothing goes out yet");
        let mut rx0 = rx.clone();
        tokio::select! {
            _ = gtm_db::paused::lifted() => {}
            _ = rx0.wait_for(|stop| *stop) => return Ok(()),
        }
    }
    loop {
        let mut rx2 = rx.clone();
        let stopped = async move {
            while !*rx2.borrow() {
                if rx2.changed().await.is_err() {
                    break;
                }
            }
        };
        match run_until(stopped).await {
            Ok(()) => return Ok(()),
            Err(e) if *rx.borrow() => return Err(e),
            Err(e) => {
                gtm_jobs::mark_restarting();
                eprintln!(
                    "gtm worker: ended ({e}); starting again in {} s",
                    backoff.as_secs()
                );
                let mut rx3 = rx.clone();
                tokio::select! {
                    _ = tokio::time::sleep(backoff) => {}
                    _ = rx3.changed() => return Ok(()),
                }
                backoff = (backoff * 2).min(Duration::from_secs(60));
            }
        }
    }
}

/// The worker until `stop` resolves (the desktop app stops it on quit; the binary on Ctrl-C / SIGTERM).
pub async fn run_until(
    stop: impl std::future::Future<Output = ()> + Send + 'static,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is not set")?;
    let concurrency = std::env::var("WORKER_CONCURRENCY")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(24);
    let db = gtm_db::connect(&url, u32::try_from(concurrency).unwrap_or(24) + 4).await?;
    let handover: bool = sqlx::query_scalar("select pipeline.install_handover()")
        .fetch_one(&db)
        .await?;
    gtm_telemetry::start(Some(db.clone()));
    crate::api::data_source::keep_loaded(db.clone());
    let mut tasks = tasks(&db);
    tasks.finish_first(OUTWARD);
    // WORKER_ONLY=a,b: only those tasks (side-by-side checks against another app's database).
    if let Some(only) = std::env::var("WORKER_ONLY").ok().filter(|v| !v.is_empty()) {
        let names: Vec<&str> = only.split(',').map(str::trim).collect();
        tasks.only(&names);
    }
    let can_run = tasks.names();
    // The desktop app is the only worker on its database: whatever an earlier launch held is gone with it.
    let sole = std::env::var("GTM_DESKTOP").as_deref() == Ok("1");
    match crate::api::actions::runs::sweep(&db, sole).await {
        Ok(n) if n > 0 => eprintln!("gtm worker: {n} interrupted jobs handed back"),
        Ok(_) => {}
        Err(e) => eprintln!("gtm worker: interrupted jobs: {e}"),
    }
    // In-process AI work from an earlier launch (Ask AI answers, ABM drafts) can't be running any more.
    if sole {
        let n = gtm_areas::recovery::at_start(&db).await;
        if n > 0 {
            eprintln!("gtm worker: {n} interrupted AI tasks ended");
        }
    }
    // Approvals a crash left decided but never started: run now (after the sweep, which flags ones that had started).
    let approvals_api = crate::api::Api::from_env(db.clone());
    let ran = crate::api::actions::chat_tools::recover_dispatches(&approvals_api, sole).await;
    if ran > 0 {
        eprintln!("gtm worker: {ran} approved actions started after a restart");
    }
    let mut runner = Runner::new(
        db.clone(),
        tasks,
        concurrency,
        &format!("rust-{}", gtm_jobs::boot_id()),
    );
    runner.sole = sole;
    if sole {
        runner.grace = gtm_jobs::GRACE_DESKTOP;
    }
    let stop_runner = runner.stopper();
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    // Only schedules this worker can run (the rest stay with Node's crontab until their task is ported).
    let schedules: Vec<_> = cron::crontab()?
        .into_iter()
        .filter(|s| can_run.contains(&s.task))
        .collect();
    eprintln!(
        "gtm worker: {concurrency} slots, {} schedules, hand-over from Node {}",
        schedules.len(),
        if handover {
            "on"
        } else {
            "off (no Node queue in this database)"
        }
    );
    // Tools connected before this version could store their data start now.
    let link_db = db.clone();
    tokio::spawn(async move {
        if let Err(e) = gtm_areas::wh::link::sync_all(&link_db).await {
            eprintln!("gtm worker: warehouse link: {e}");
        }
    });
    let cron_db = db.clone();
    let cron_task = tokio::spawn(async move { cron::run(cron_db, schedules, stop_rx).await });
    // Every minute: runs whose lease ran out, approvals nobody answered, sends left open (runs.rs).
    let sweep_db = db.clone();
    let approvals_api = approvals_api.clone();
    let mut sweep_stop = stop_tx.subscribe();
    let sweep_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = tokio::time::sleep(gtm_jobs::SWEEP) => {}
                _ = sweep_stop.changed() => break,
            }
            match crate::api::actions::runs::sweep(&sweep_db, false).await {
                Ok(n) if n > 0 => eprintln!("gtm worker: {n} interrupted jobs handed back"),
                Ok(_) => {}
                Err(e) => eprintln!("gtm worker: sweep: {e}"),
            }
            crate::api::actions::chat_tools::recover_dispatches(&approvals_api, false).await;
            // The Chief's plans: check-ins whose day came, and a next step a crash left unqueued.
            crate::api::actions::goal::sweep(&sweep_db).await;
            // Budgets at their alert level or used up: a card on Work, once a month each.
            if let Err(e) = gtm_areas::b::budgets::note_levels(&sweep_db).await {
                eprintln!("gtm worker: budget cards: {e}");
            }
        }
    });
    tokio::spawn(async move {
        stop.await;
        eprintln!("gtm worker: stopping");
        stop_runner();
        let _ = stop_tx.send(true);
    });
    let ran = runner.run().await;
    sweep_task.abort();
    // Runs cut short by a normal quit: their last words are written, and the try isn't counted against them.
    match crate::api::actions::runs::closed(&db).await {
        Ok(n) if n > 0 => eprintln!("gtm worker: {n} runs go on at the next start"),
        Ok(_) => {}
        Err(e) => eprintln!("gtm worker: runs on hold: {e}"),
    }
    ran?;
    cron_task.await??;
    Ok(())
}

pub async fn shutdown_signal() {
    #[cfg(unix)]
    let term = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    // Windows has no SIGTERM: Ctrl-C (and Ctrl-Break / close, which arrive as it) only.
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term => {}
    }
}

/// Competitors and the website read (Node `pipeline/worker.ts`): the monthly and fill-in research ticks, a research
/// or structure run someone asked for, and the weekly website re-read.
fn competitor_tasks(t: &mut Tasks, db: &gtm_db::PgPool) {
    use gtm_areas::competitors::{linkedin, search_research, structure};
    let comp = gtm_areas::competitors::Comp::from_env(db.clone());
    let s = |v: &serde_json::Value| {
        v.as_str()
            .map(str::to_owned)
            .or_else(|| (!v.is_null()).then(|| v.to_string()))
    };
    let list = |v: &serde_json::Value| {
        v.as_array().map(|a| {
            a.iter()
                .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_owned))
                .collect::<Vec<String>>()
        })
    };
    for (task, kind) in [
        ("competitors_monthly", "monthly"),
        ("competitors_fill", "fill"),
    ] {
        let c = comp.clone();
        t.add(task, Duration::from_secs(3600), move |_: Job| {
            let c = c.clone();
            async move {
                search_research::tick_competitor_research(&c, kind).await?;
                linkedin::tick_linkedin_research(&c, kind).await?;
                Ok(())
            }
        });
    }
    let c = comp.clone();
    t.add(
        "linkedin_research",
        Duration::from_secs(1800),
        move |j: Job| {
            let c = c.clone();
            async move {
                let Some(co) = s(&j.payload["companyId"]).filter(|x| !x.is_empty()) else {
                    return Ok(());
                };
                let user = s(&j.payload["userId"]).filter(|x| !x.is_empty());
                let o = linkedin::LiOpts {
                    why: "asked".into(),
                    user_id: user.clone(),
                    force: true,
                    only_new: false,
                    domains: list(&j.payload["domains"]),
                };
                linkedin::run_linkedin_research(&c, &co, o).await?;
                linkedin::write_reads(&c, &co, user.as_deref()).await;
                Ok(())
            }
        },
    );
    let c = comp.clone();
    t.add(
        "competitor_research",
        Duration::from_secs(1800),
        move |j: Job| {
            let c = c.clone();
            async move {
                let Some(co) = s(&j.payload["companyId"]).filter(|x| !x.is_empty()) else {
                    return Ok(());
                };
                let o = search_research::ResearchOpts {
                    why: "asked".into(),
                    user_id: s(&j.payload["userId"]).filter(|x| !x.is_empty()),
                    domains: list(&j.payload["domains"]),
                    markets: list(&j.payload["markets"]),
                    force: true,
                    only_new: false,
                };
                search_research::run_competitor_research(&c, &co, o)
                    .await
                    .map(|_| ())
            }
        },
    );
    // The AI follow-ups of competitor research: Ask AI's read, the site-structure read and its takeaways.
    let c = comp.clone();
    t.add(
        gtm_areas::competitors::follow::TASK,
        Duration::from_secs(1800),
        move |j: Job| {
            let c = c.clone();
            async move { gtm_areas::competitors::follow::run(&c, &j.payload).await }
        },
    );
    let c = comp.clone();
    t.add(
        "competitor_structure",
        Duration::from_secs(1800),
        move |j: Job| {
            let c = c.clone();
            async move {
                let p = &j.payload;
                let Some(co) = s(&p["companyId"]).filter(|x| !x.is_empty()) else {
                    return Ok(());
                };
                let domain = s(&p["domain"]).filter(|x| !x.is_empty());
                let takeaways = gtm_areas::competitors::net::truthy(&p["takeaways"]);
                match domain {
                    Some(d) if takeaways => structure::rewrite_takeaways(
                        &c,
                        &co,
                        &d,
                        &s(&p["userId"]).unwrap_or_else(|| "system".into()),
                    )
                    .await
                    .map(|_| ()),
                    d => {
                        let o = structure::RunOpts {
                            why: "asked".into(),
                            user_id: s(&p["userId"]).filter(|x| !x.is_empty()),
                            domains: d.map(|d| vec![d]),
                            force: true,
                        };
                        structure::run_structure(&c, &co, o).await.map(|_| ())
                    }
                }
            }
        },
    );
    let c = comp;
    t.add(
        "tick_site_reread",
        Duration::from_secs(1800),
        move |_: Job| {
            let c = c.clone();
            async move {
                gtm_areas::site::reader::tick_site_reread(&c)
                    .await
                    .map(|_| ())
            }
        },
    );
}
