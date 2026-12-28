//! Playbooks' actions (the app's `pipeline/actions/playbooks.ts`): write one in plain English, change it in words, test
//! it on 10 people, turn it on (a daily schedule) or off, delete it; goal playbooks' plan and its yes; the influencer
//! finder's steps. The words become steps through the company's AI mapped onto the catalogue and checked by the
//! playbook rules (with AI off, those rules alone). Our AI never writes. The trigger actions are the triggers port's.
use super::playbook_jobs::{log_reading, schedule_goal};
use super::{AErr, AR, Cx, bad, g, sv};
use gtm_areas::b::ai::{self, Ask};
use gtm_areas::b::jobs::{Opts, enqueue};
use gtm_areas::b::playbook_data::{
    finder_of, launches_kind, outreach_of, playbook_of, put_recs, save_outreach, save_people,
};
use gtm_areas::b::{now_iso, pb};
use gtm_areas::toolkit::js;
use serde_json::{Map, Value, json};

/// `String(v ?? "").trim().slice(0, n)`.
fn str_(v: &Value, n: usize) -> String {
    js::slice(js::trim(&sv(v)), n)
}
fn ok() -> AR {
    Ok(json!({ "ok": true }))
}
fn other<T: std::fmt::Display>(x: T) -> AErr {
    AErr::Other(x.to_string())
}

/// The playbook named in the body (`{ id }`), or None.
async fn named(cx: &Cx<'_>, b: &Value) -> Result<Option<Value>, AErr> {
    Ok(playbook_of(cx.db(), cx.co(), &str_(g(b, "id"), 60)).await?)
}
async fn job(cx: &Cx<'_>, kind: &str, id: &str) -> AR {
    let (j, _) = enqueue(
        cx.db(),
        cx.co(),
        kind,
        &json!({ "id": id }),
        Opts {
            why: Some("asked"),
            user_id: Some(cx.s.user.id.as_str()),
            many: true,
            ..Default::default()
        },
    )
    .await?;
    Ok(json!({ "jobId": j }))
}

/// The company's AI maps each line onto catalogue steps; anything unreadable falls back to the reader.
async fn ai_mapping(cx: &Cx<'_>, text: &str) -> Option<Value> {
    let list = pb::CATALOGUE
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| format!("{}: {}", js::tpl(&c["id"]), js::tpl(&c["label"])))
        .collect::<Vec<_>>()
        .join("\n");
    let system = format!(
        "You turn a B2B marketer's playbook, written in plain words, into steps from this fixed list. Use only these ids; a line that asks for something not in the list gets no steps.\n{list}\nAnswer JSON {{\"lines\":[{{\"line\":0,\"steps\":[\"…\"]}}]}} with lines numbered from 0 in the order given."
    );
    let r = ai::ask(
        cx.db(),
        cx.co(),
        Some(cx.s.user.id.as_str()),
        Ask {
            system: Some(&system),
            prompt: text,
            effort: Some("low"),
            max_tokens: Some(800),
            fixture: Some(("playbook_steps", vec![])),
            ..Default::default()
        },
    )
    .await
    .ok()?;
    let t = &r.text;
    let (a, z) = (t.find('{')?, t.rfind('}')?);
    let j: Value = serde_json::from_str(t.get(a..=z)?).ok()?;
    j["lines"].is_array().then(|| j["lines"].clone())
}

/// Any goal: the company's AI picks the plays from every agent's list; its answer is checked, and with AI off (or an
/// answer that doesn't read) the built-in picker does it.
async fn ai_plays(cx: &Cx<'_>, goal: &Value) -> Value {
    let mut parts: Vec<String> = vec![];
    if js::truthy(&goal["what"]) {
        parts.push(js::string(&goal["what"]));
    }
    if !goal["budget"].is_null() {
        parts.push(format!("Budget: ${}", js::string(&goal["budget"])));
    }
    if js::truthy(&goal["by"]) {
        parts.push(format!("By: {}", js::string(&goal["by"])));
    }
    let ask = parts.join("\n");
    let what = if goal["what"].is_null() {
        ask.clone()
    } else {
        js::string(&goal["what"])
    };
    let system = pb::pick_prompt();
    let r = ai::ask(
        cx.db(),
        cx.co(),
        Some(cx.s.user.id.as_str()),
        Ask {
            system: Some(&system),
            prompt: &ask,
            effort: Some("medium"),
            max_tokens: Some(900),
            fixture: Some(("goal_plays", vec![])),
            ..Default::default()
        },
    )
    .await;
    match r {
        Ok(a) => pb::check_picked(&what, Some(&Value::String(a.text))),
        Err(_) => pb::check_picked(&what, None),
    }
}

/// The check for any goal, from its steps.
fn covered(goal: &Value, steps: &Value) -> Value {
    let list: Vec<Value> = steps
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["step"].as_str() != Some("g.review.custom"))
        .map(|x| {
            let name = if js::truthy(&x["step"]) {
                pb::step_of(&js::string(&x["step"]))
                    .map(|s| s["label"].clone())
                    .filter(|l| !l.is_null())
                    .unwrap_or_else(|| x["says"].clone())
            } else {
                x["says"].clone()
            };
            let mut m = Map::new();
            m.insert("name".into(), name);
            m.insert("can".into(), x["can"].clone());
            if !x["agent"].is_null() {
                m.insert("agent".into(), x["agent"].clone());
            }
            if !x["why"].is_null() {
                m.insert("why".into(), x["why"].clone());
            }
            Value::Object(m)
        })
        .collect();
    pb::cover_check(goal, &list, chrono::Utc::now())
}

/// A people playbook that's on: one daily schedule at 08:00.
async fn schedule(cx: &Cx<'_>, pid: &str, name: &str, on: bool) -> Result<(), AErr> {
    let tz = gtm_areas::schedules::cards::schedule_tz(cx.db(), cx.co(), &format!("playbook:{pid}"))
        .await;
    let next = on
        .then(|| {
            gtm_areas::b::schedules::next_run(
                &json!({ "frequency": "daily", "time": "08:00", "on": true }),
                chrono::Utc::now().timestamp_millis(),
                &tz,
            )
        })
        .flatten()
        .and_then(chrono::DateTime::from_timestamp_millis);
    sqlx::query("insert into agent_schedules (company_id, id, agent, name, job, input, frequency, time, enabled, price, next_at, tz) values ($1::uuid, $2, 'chief', $3, 'playbook.run', $4::jsonb, 'daily', '08:00', $5, 'Usual cost shown on the playbook', $6, $7)
           on conflict (company_id, id) do update set name = excluded.name, enabled = excluded.enabled, next_at = case when excluded.enabled then coalesce(agent_schedules.next_at, excluded.next_at) else null end, updated_at = now()")
        .bind(cx.co())
        .bind(format!("playbook:{pid}"))
        .bind(name)
        .bind(gtm_areas::wh::store::stringify(&json!({ "id": pid })))
        .bind(on)
        .bind(next)
        .bind(&tz)
        .execute(cx.db())
        .await?;
    Ok(())
}

/// The actions this file answers (all need an editor).
pub const NAMES: &[&str] = &[
    "chief.draftPlaybook",
    "chief.logGoal",
    "chief.pickPlays",
    "chief.updatePlaybook",
    "chief.testPlaybook",
    "chief.editSteps",
    "chief.planGoal",
    "chief.finderStep",
    "chief.approvePlan",
    "chief.askForStep",
    "chief.deletePlaybook",
];

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    match name {
        "chief.draftPlaybook" => draft(cx, b).await,
        "chief.logGoal" => log_goal(cx, b).await,
        "chief.pickPlays" => {
            let goal = pb::read_goal(&str_(g(b, "text"), 6000), chrono::Utc::now());
            match goal {
                Some(goal) if goal["kind"] == "custom" => Ok(ai_plays(cx, &goal).await),
                _ => Err(bad("Say the goal first")),
            }
        }
        "chief.updatePlaybook" => update(cx, b).await,
        "chief.testPlaybook" => {
            let p = named(cx, b)
                .await?
                .ok_or_else(|| bad("That playbook is gone"))?;
            if js::truthy(&p["goal"]) {
                return Err(bad("A goal playbook makes a plan instead of a test"));
            }
            job(cx, "playbook.test", &js::string(&p["id"])).await
        }
        "chief.editSteps" => edit_steps(cx, b).await,
        "chief.planGoal" => {
            let p = named(cx, b)
                .await?
                .filter(|p| js::truthy(&p["goal"]))
                .ok_or_else(|| bad("That goal playbook is gone"))?;
            let cost = if p["goal"]["plan"]["cost"].is_null() {
                json!("")
            } else {
                p["goal"]["plan"]["cost"].clone()
            };
            let plan = json!({ "state": "researching", "at": now_iso(), "research": [], "items": [], "cost": cost });
            let mut goal = p["goal"].as_object().cloned().unwrap_or_default();
            goal.insert("plan".into(), plan);
            sqlx::query("update playbooks set goal = $3::jsonb, updated_at = now() where company_id = $1::uuid and id = $2")
                .bind(cx.co())
                .bind(js::string(&p["id"]))
                .bind(gtm_areas::wh::store::stringify(&Value::Object(goal)))
                .execute(cx.db())
                .await?;
            job(cx, "goal.plan", &js::string(&p["id"])).await
        }
        "chief.finderStep" => finder_step(cx, b).await,
        "chief.approvePlan" => {
            let p = named(cx, b).await?;
            match p {
                Some(p)
                    if js::truthy(&p["goal"]["plan"]) && p["goal"]["plan"]["state"] == "ready" =>
                {
                    job(cx, "goal.approvePlan", &js::string(&p["id"])).await
                }
                _ => Err(bad("There's no plan waiting for a yes")),
            }
        }
        "chief.askForStep" => {
            let p = named(cx, b).await?;
            let step = p.as_ref().and_then(|p| {
                p["steps"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|x| js::strict_eq(&x["key"], g(b, "key")) && x["can"] == "no")
                    .cloned()
            });
            let (Some(p), Some(step)) = (p, step) else {
                return Err(bad("That step is gone"));
            };
            let pid = js::string(&p["id"]);
            let card = json!({ "id": format!("ask:{pid}:{}", js::tpl(&step["key"])), "agent": "chief", "grp": "waiting", "who": "the GTM Engineers team",
                "title": format!("Asked our team for a step: “{}”", js::slice(&js::tpl(&step["says"]), 80)),
                "sub": format!("In the playbook “{}”", js::tpl(&p["name"])), "source": format!("playbook:{pid}") });
            super::work::put_need(cx, &card).await?;
            ok()
        }
        "chief.deletePlaybook" => {
            let id = str_(g(b, "id"), 60);
            sqlx::query("delete from agent_schedules where company_id = $1::uuid and id = $2")
                .bind(cx.co())
                .bind(format!("playbook:{id}"))
                .execute(cx.db())
                .await?;
            sqlx::query("delete from agent_triggers where company_id = $1::uuid and then_do->>'kind' = 'playbook' and then_do->>'id' = $2")
                .bind(cx.co())
                .bind(&id)
                .execute(cx.db())
                .await?;
            sqlx::query("delete from playbooks where company_id = $1::uuid and id = $2")
                .bind(cx.co())
                .bind(&id)
                .execute(cx.db())
                .await?;
            ok()
        }
        _ => Err(AErr::Other(format!("No action called {name}"))),
    }
}

/// New: `{ text }`. Changed in words: `{ id, change }` (the words are added to the playbook and it's read again).
async fn draft(cx: &Cx<'_>, b: &Value) -> AR {
    let named_id = js::truthy(g(b, "id"));
    let old = if named_id { named(cx, b).await? } else { None };
    if named_id && old.is_none() {
        return Err(bad("That playbook is gone"));
    }
    let text = match &old {
        Some(o) => format!("{}\n{}", js::tpl(&o["prompt"]), str_(g(b, "change"), 2000)),
        None => str_(g(b, "text"), 6000),
    };
    if text.encode_utf16().count() < 12 {
        return Err(bad("Write what the playbook should do, one step a line"));
    }
    let now = chrono::Utc::now();
    // A goal (followers, an ads budget, influencer prices) needs no step mapping: its kind's steps.
    let first = pb::read_playbook(&text, None, now, None);
    // Any goal: the plays agreed in the chat (checked again here), or picked now for a change in words.
    let g0 = (first["goal"]["kind"] == "custom").then(|| first["goal"].clone());
    let mut r = match &g0 {
        Some(g0) => {
            let picked = if js::truthy(g(b, "picked")) {
                let what = if g0["what"].is_null() {
                    text.clone()
                } else {
                    js::string(&g0["what"])
                };
                pb::check_picked(&what, Some(g(b, "picked")))
            } else {
                ai_plays(cx, g0).await
            };
            pb::read_playbook(&text, None, now, Some(&picked))
        }
        None if js::truthy(&first["goal"]) => first,
        None => {
            let lines = ai_mapping(cx, &text).await;
            pb::read_playbook(&text, lines.as_ref(), now, None)
        }
    };
    if r["goal"]["kind"] == "custom" {
        let check = covered(&r["goal"], &r["steps"]);
        r["goal"]["check"] = check;
    }
    let id = match &old {
        Some(o) => js::string(&o["id"]),
        None => format!(
            "pb-{}",
            gtm_areas::b::playbook_abm::radix36(chrono::Utc::now().timestamp_millis() as u64)
        ),
    };
    // Changed in words: the goal is read again; its readings stay, the plan is made again.
    let goal = js::truthy(&r["goal"]).then(|| {
        let mut m = r["goal"].as_object().cloned().unwrap_or_default();
        if let Some(p) = old
            .as_ref()
            .map(|o| &o["goal"]["progress"])
            .filter(|p| js::truthy(p))
        {
            m.insert("progress".into(), p.clone());
        }
        Value::Object(m)
    });
    let name = match &old {
        Some(o) => js::tpl(&o["name"]),
        None => js::tpl(&r["name"]),
    };
    let url = r["url"].as_str().map(str::to_owned);
    sqlx::query("insert into playbooks (company_id, id, name, prompt, steps, url, created_by, goal) values ($1::uuid, $2, $3, $4, $5::jsonb, $6, $7::uuid, $8::jsonb)
             on conflict (company_id, id) do update set prompt = excluded.prompt, steps = excluded.steps, url = excluded.url, tested = null, goal = excluded.goal, updated_at = now()")
        .bind(cx.co())
        .bind(&id)
        .bind(name)
        .bind(&text)
        .bind(gtm_areas::wh::store::stringify(&r["steps"]))
        .bind(url)
        .bind(cx.user_id())
        .bind(goal.map(|v| gtm_areas::wh::store::stringify(&v)))
        .execute(cx.db())
        .await?;
    playbook_of(cx.db(), cx.co(), &id)
        .await?
        .ok_or_else(|| other("the playbook was not saved"))
}

async fn log_goal(cx: &Cx<'_>, b: &Value) -> AR {
    let p = named(cx, b).await?;
    let counts_itself = |p: &Value| {
        let k = &p["goal"]["kind"];
        k != "custom" && !(k == "followers" && p["goal"]["handles"] == "none")
    };
    let Some(p) = p.filter(|p| !counts_itself(p)) else {
        return Err(bad("That goal counts its numbers itself"));
    };
    let raw = sv(g(b, "value"));
    let raw = gtm_areas::search::jre(r"[,\s]", "g").replace_all(&raw, "");
    let v = js::to_number(&Value::String(raw.into_owned()));
    if !v.is_finite() || v < 0. || v > 1e12 {
        return Err(bad("Type the number as it is today"));
    }
    log_reading(cx.db(), cx.co(), &js::string(&p["id"]), v)
        .await
        .map_err(AErr::Other)?;
    ok()
}

async fn update(cx: &Cx<'_>, b: &Value) -> AR {
    let p = named(cx, b)
        .await?
        .ok_or_else(|| bad("That playbook is gone"))?;
    let patch = g(b, "patch");
    let old_name = js::tpl(&p["name"]);
    let name = match patch.get("name") {
        Some(n) => {
            let s = str_(n, 120);
            if s.is_empty() { old_name.clone() } else { s }
        }
        None => old_name.clone(),
    };
    let old_state = js::tpl(&p["state"]);
    let state = match g(patch, "state").as_str() {
        Some(s @ ("on" | "off")) => s.to_owned(),
        _ => old_state.clone(),
    };
    let pid = js::string(&p["id"]);
    if js::truthy(&p["goal"]) {
        if state == "on" && p["goal"]["plan"]["state"] != "approved" {
            return Err(bad("Make the plan and approve it first"));
        }
        save_name_state(cx, &pid, &name, &state).await?;
        if state != old_state || name != old_name {
            schedule_goal(cx.db(), cx.co(), &pid, &name, state == "on").await?;
        }
        return ok();
    }
    if state == "on" {
        let src = p["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| x["step"].as_str().is_some_and(|s| s.starts_with("src.")));
        let Some(src) = src else {
            return Err(bad(
                "Say where the people come from first (a LinkedIn page, website visitors…)",
            ));
        };
        if src["can"] != "yes" {
            let why = if src["why"].is_null() {
                "its first step isn't ready".to_owned()
            } else {
                js::string(&src["why"])
            };
            return Err(bad(format!("Can't turn it on yet: {why}")));
        }
    }
    save_name_state(cx, &pid, &name, &state).await?;
    if state != old_state || name != old_name {
        schedule(cx, &pid, &name, state == "on").await?;
    }
    ok()
}
async fn save_name_state(cx: &Cx<'_>, pid: &str, name: &str, state: &str) -> Result<(), AErr> {
    sqlx::query("update playbooks set name = $3, state = $4, updated_at = now() where company_id = $1::uuid and id = $2")
        .bind(cx.co())
        .bind(pid)
        .bind(name)
        .bind(state)
        .execute(cx.db())
        .await?;
    Ok(())
}

/// The person's own steps: reorder, remove, add from the list, or describe one.
async fn edit_steps(cx: &Cx<'_>, b: &Value) -> AR {
    let p = named(cx, b)
        .await?
        .ok_or_else(|| bad("That playbook is gone"))?;
    let keys: Vec<String> = match g(b, "keys").as_array() {
        Some(a) => a.iter().map(|k| str_(k, 80)).take(40).collect(),
        None => p["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| js::tpl(&x["key"]))
            .collect(),
    };
    let add: Vec<String> = g(b, "add")
        .as_array()
        .map(|a| a.iter().map(|k| str_(k, 40)).take(10).collect())
        .unwrap_or_default();
    let words = str_(g(b, "words"), 400);
    let steps = pb::edit_steps(
        &p,
        &keys,
        Some(&add),
        Some(&words),
        p["goal"]["kind"] == "custom",
    )
    .map_err(bad)?;
    if steps.as_array().is_none_or(Vec::is_empty) {
        return Err(bad("Keep at least one step"));
    }
    // A goal's plan is made from its steps: a changed list makes the plan again (the readings stay).
    let goal = js::truthy(&p["goal"]).then(|| {
        let mut m = p["goal"].as_object().cloned().unwrap_or_default();
        m.shift_remove("plan");
        Value::Object(m)
    });
    let pid = js::string(&p["id"]);
    sqlx::query("update playbooks set steps = $3::jsonb, tested = null, goal = coalesce($4::jsonb, goal), updated_at = now() where company_id = $1::uuid and id = $2")
        .bind(cx.co())
        .bind(&pid)
        .bind(gtm_areas::wh::store::stringify(&steps))
        .bind(goal.map(|v| gtm_areas::wh::store::stringify(&v)))
        .execute(cx.db())
        .await?;
    if js::truthy(&p["goal"]) && p["state"] == "on" {
        sqlx::query("update playbooks set state = 'off' where company_id = $1::uuid and id = $2")
            .bind(cx.co())
            .bind(&pid)
            .execute(cx.db())
            .await?;
        schedule_goal(cx.db(), cx.co(), &pid, &js::tpl(&p["name"]), false).await?;
    }
    playbook_of(cx.db(), cx.co(), &pid)
        .await?
        .ok_or_else(|| other("the playbook is gone"))
}

/// The influencer finder: launches (picked for you, or pasted), who boosted them, asks, prices, picks.
async fn finder_step(cx: &Cx<'_>, b: &Value) -> AR {
    let p = named(cx, b)
        .await?
        .filter(|p| p["goal"]["kind"] == "influencers")
        .ok_or_else(|| bad("That influencer playbook is gone"))?;
    let pid = js::string(&p["id"]);
    let (db, co) = (cx.db(), cx.co());
    let what = str_(g(b, "what"), 20);
    match what.as_str() {
        "findLaunches" => return job(cx, "goal.findLaunches", &pid).await,
        "readPeople" => {
            if finder_of(db, co, &pid).await?.0.is_empty() {
                return Err(bad("Add launches first"));
            }
            return job(cx, "goal.readBoosters", &pid).await;
        }
        "askToday" => return job(cx, "goal.rateBatch", &pid).await,
        "pick" => return job(cx, "goal.pick", &pid).await,
        "sendEmails" => return job(cx, "goal.sendEmails", &pid).await,
        "warmed" => {
            let mut o = outreach_of(db, co, &pid)
                .await?
                .as_object()
                .cloned()
                .unwrap_or_default();
            o.insert("warmed".into(), json!(g(b, "on") == &json!(true)));
            save_outreach(db, co, &pid, &Value::Object(o)).await?;
            return ok();
        }
        _ => {}
    }
    let (launches, people) = finder_of(db, co, &pid).await?;
    let kind = launches_kind(&pid);
    match what.as_str() {
        "addLaunches" => {
            let add: Vec<Value> = pb::launch_links(&str_(g(b, "links"), 4000))
                .into_iter()
                .filter(|l| !launches.iter().any(|x| js::strict_eq(&x["key"], &l["key"])))
                .collect();
            if add.is_empty() {
                return Err(bad("No new X post links in that"));
            }
            let n = add.len();
            let recs = add
                .into_iter()
                .enumerate()
                .map(|(i, x)| (js::string(&x["key"]), x, Some((launches.len() + i) as i32)))
                .collect();
            put_recs(db, co, "chief", &kind, recs, false).await?;
            Ok(json!({ "added": n }))
        }
        "removeLaunch" => {
            let key = str_(g(b, "key"), 40);
            let recs = launches
                .iter()
                .filter(|x| x["key"].as_str() != Some(key.as_str()))
                .enumerate()
                .map(|(i, x)| (js::string(&x["key"]), x.clone(), Some(i as i32)))
                .collect();
            put_recs(db, co, "chief", &kind, recs, true).await?;
            Ok(json!({ "removed": 1 }))
        }
        "dmSent" => {
            let key = str_(g(b, "key"), 40);
            let p = people
                .iter()
                .find(|x| x["key"].as_str() == Some(key.as_str()))
                .ok_or_else(|| bad("That person is gone"))?;
            let day = chrono::Utc::now().format("%Y-%m-%d").to_string();
            let mut m = p.as_object().cloned().unwrap_or_default();
            m.insert("dmSentOn".into(), json!(day));
            let asked = if p["askedOn"].is_null() {
                json!(day)
            } else {
                p["askedOn"].clone()
            };
            m.insert("askedOn".into(), asked);
            if p["state"] == "new" {
                m.insert("state".into(), json!("asked"));
            }
            save_people(db, co, &pid, &[Value::Object(m)], false).await?;
            ok()
        }
        "setPrice" | "setState" => {
            let key = str_(g(b, "key"), 40);
            let p = people
                .iter()
                .find(|x| x["key"].as_str() == Some(key.as_str()))
                .ok_or_else(|| bad("That person is gone"))?;
            let pr = if what == "setPrice" {
                pb::read_price(&str_(g(b, "price"), 80))
            } else {
                None
            };
            if what == "setPrice" && pr.is_none() {
                return Err(bad("Type a price, like $300 for a quote post"));
            }
            let state = if what == "setState" {
                str_(g(b, "state"), 10)
            } else {
                "price".into()
            };
            if !["new", "asked", "price", "picked", "no"].contains(&state.as_str()) {
                return Err(bad("Something went wrong. Refresh and try again."));
            }
            let mut m = p.as_object().cloned().unwrap_or_default();
            if let Some(Value::Object(pr)) = pr {
                for (k, v) in pr {
                    m.insert(k, v);
                }
                m.insert("from".into(), json!("typed"));
            }
            m.insert("state".into(), json!(state));
            save_people(db, co, &pid, &[Value::Object(m)], false).await?;
            ok()
        }
        _ => Err(bad("Something went wrong. Refresh and try again.")),
    }
}
