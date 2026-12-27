//! 1:1 programs (Node `pipeline/abm/programs.ts`): a plan (goal, pain hypothesis, exit rules, dated touches) filled by
//! `program_plan`, approved by a person; each due touch becomes a draft written by the AI (approved in Review) or a
//! dated task. Week 4: the coverage check. Week 8: the exit proposed, a person confirms.
use super::ctx::Ctx;
use super::plays::{acc_of, account_block, cap_hit, user_id_for};
use super::program_plan::{self as plan, PlanAccount, PlanPerson};
use super::{Error, Result, iso, new_id, say, settings};
use crate::toolkit::js;
use serde_json::{Value, json};
use sqlx::PgPool;

const ACTIVE: [&str; 4] = ["writing", "waiting_ai", "review", "sending"];

fn sv(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
fn ms_of(v: &Value) -> i64 {
    v.as_str().and_then(js::parse_date).map_or(0, |x| x as i64)
}
fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
fn iso_ms(ms: i64) -> String {
    js::iso(ms as f64).unwrap_or_default()
}

async fn account_of(db: &PgPool, company: &str, account: &str) -> Result<Value> {
    let a: Option<Value> = sqlx::query_scalar(
        "select to_jsonb(a) || jsonb_build_object('attrs', e.attrs) from abm_accounts a left join entities e on e.id::text = a.entity_id
          where a.id = $1 and a.company_id = $2 and a.excluded is distinct from 'removed'",
    )
    .bind(account)
    .bind(company)
    .fetch_optional(db)
    .await?;
    match a {
        Some(a) => Ok(a),
        None => say(404, "Not found"),
    }
}
async fn people_of(db: &PgPool, company: &str, account: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(&format!(
        "select jsonb_build_object('id', id, 'name', name, 'title', title, 'email', email, 'role', role, 'replied_at', {}, 'dnc', dnc, 'left_at', {})
           from abm_people where company_id = $1 and account_id = $2",
        iso("replied_at"),
        iso("left_at")
    ))
    .bind(company)
    .bind(account)
    .fetch_all(db)
    .await?)
}
fn plan_people(ppl: &[Value]) -> Vec<PlanPerson> {
    ppl.iter()
        .map(|p| PlanPerson {
            id: sv(&p["id"]),
            name: sv(&p["name"]),
            role: p["role"].as_str().map(str::to_owned),
            replied: !p["replied_at"].is_null(),
            dnc: js::truthy(&p["dnc"]),
            left: !p["left_at"].is_null(),
        })
        .collect()
}

/// Start programs: on ABM accounts by id, or on Outbound records (added to ABM as tier 1 first). Each gets a draft plan.
pub async fn create(db: &PgPool, company: &str, by: &str, b: &Value) -> Result<Value> {
    let template = b["template"]
        .as_str()
        .filter(|t| plan::TEMPLATES.iter().any(|x| x.0 == *t))
        .unwrap_or("tier1");
    let mut ids: Vec<String> = vec![];
    let mut push = |s: String| {
        if !ids.contains(&s) {
            ids.push(s);
        }
    };
    if js::truthy(&b["accountId"]) {
        push(js::string(&b["accountId"]));
    }
    for x in b["accountIds"].as_array().into_iter().flatten() {
        push(js::string(x));
    }
    let ents: Vec<String> = b["entityIds"]
        .as_array()
        .map(|a| a.iter().take(50).map(js::string).collect())
        .unwrap_or_default();
    if !ents.is_empty() {
        let have: Vec<String> = sqlx::query_scalar("select entity_id from abm_accounts where company_id = $1 and entity_id = any($2) and excluded is distinct from 'removed'")
            .bind(company).bind(&ents).fetch_all(db).await?;
        let missing: Vec<Value> = ents
            .iter()
            .filter(|e| !have.contains(e))
            .map(|e| json!({ "entityId": e, "tier": 1 }))
            .collect();
        if !missing.is_empty() {
            super::accounts::pick(db, company, by, &missing).await?;
        }
        let got: Vec<String> = sqlx::query_scalar("select id from abm_accounts where company_id = $1 and entity_id = any($2) and excluded is distinct from 'removed'")
            .bind(company).bind(&ents).fetch_all(db).await?;
        for id in got {
            push(id);
        }
    }
    if ids.is_empty() {
        return say(400, "Pick an account");
    }
    let st = settings::get(db, company).await?;
    let first_owner = settings::strings(&st["owners"]).into_iter().next();
    let mut out = vec![];
    for account in ids.iter().take(50) {
        let a = account_of(db, company, account).await?;
        let mut acc = acc_of(&a);
        acc.stage = "unknown".into();
        if let Some(bl) = account_block(&acc, &st) {
            return say(422, format!("{} is a {}", acc.name, bl.to_lowercase()));
        }
        let ppl = people_of(db, company, account).await?;
        let sigs: Vec<(String, Value)> = sqlx::query_as("select kind, detail from abm_signals where company_id = $1 and account_id = $2 and at > now() - interval '30 days' order by at desc limit 10")
            .bind(company).bind(account).fetch_all(db).await?;
        let doc: Option<Value> = sqlx::query_scalar(
            "select doc from company_state where company_id = $1 and key = 'search'",
        )
        .bind(company)
        .fetch_optional(db)
        .await
        .unwrap_or(None);
        let offer = doc
            .as_ref()
            .map(|d| &d["context"]["offerings"][0])
            .filter(|v| !v.is_null())
            .map(js::string)
            .unwrap_or_default();
        let signals: Vec<String> = sigs
            .iter()
            .map(|(k, d)| {
                let extra = if js::truthy(&d["title"]) {
                    format!(" {}", js::string(&d["title"]))
                } else if js::truthy(&d["path"]) {
                    format!(" {}", js::string(&d["path"]))
                } else {
                    String::new()
                };
                format!("{}{extra}", k.replace('_', " "))
            })
            .collect();
        let emp = js::to_number(&a["attrs"]["employees"]);
        let pa = PlanAccount {
            name: acc.name.clone(),
            industry: sv(&a["attrs"]["industry"]),
            employees: (emp != 0. && !emp.is_nan() && !a["attrs"]["employees"].is_null())
                .then_some(emp),
            signals,
        };
        let owner = acc.owner_email.clone().or_else(|| first_owner.clone());
        let p = plan::build_plan(
            template,
            &pa,
            &plan_people(&ppl),
            owner.as_deref().unwrap_or(""),
            &offer,
        );
        let id = new_id("pg");
        let start = now_ms();
        let mut tx = db.begin().await?;
        sqlx::query("update abm_programs set state = 'ended', ended_at = now(), outcome = 'stop' where company_id = $1 and account_id = $2 and state = 'draft'")
            .bind(company).bind(account).execute(&mut *tx).await?;
        sqlx::query("insert into abm_programs (id, company_id, account_id, template, state, goal, pain, exit, weeks, owner_email, start_at, created_by) values ($1,$2,$3,$4,'draft',$5,$6,$7,$8,$9,$10::timestamptz,$11)")
            .bind(&id).bind(company).bind(account).bind(template).bind(&p.goal).bind(&p.pain).bind(json!(p.exit)).bind(p.weeks as i32)
            .bind(&owner).bind(iso_ms(start)).bind(by).execute(&mut *tx).await?;
        for t in &p.touches {
            sqlx::query("insert into abm_program_touches (id, company_id, program_id, week, day, channel, role, person_id, owner_email, title, brief, due_at) values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12::timestamptz)")
                .bind(new_id("pt")).bind(company).bind(&id).bind(t.week as i32).bind(t.day as i32).bind(t.channel).bind(t.role).bind(&t.person_id)
                .bind(&owner).bind(&t.title).bind(&t.brief).bind(iso_ms(plan::touch_date_ms(start, t.week, t.day))).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        out.push(get(db, company, &id).await?);
    }
    Ok(json!({ "programs": out }))
}

/// Touches follow their draft or task: sent / done / skipped, and stop on reply.
async fn settle(db: &PgPool, company: &str, program: Option<&str>) -> Result<()> {
    sqlx::query("update abm_program_touches t set status = case when x.status = 'sent' then 'sent' when x.status = 'done' then 'done' when x.status in ('skipped','stopped') then 'skipped' else t.status end,
        note = case when x.status = 'stopped' then coalesce(x.error, 'Stopped') when x.status = 'skipped' then 'Skipped in Review' else t.note end
      from abm_actions x where x.id = t.action_id and t.company_id = $1 and ($2::text is null or t.program_id = $2) and t.status in ('drafted','task') and x.status in ('sent','done','skipped','stopped')")
        .bind(company).bind(program).execute(db).await?;
    Ok(())
}

fn row_sql() -> String {
    format!(
        "jsonb_build_object('id', id, 'account_id', account_id, 'template', template, 'state', state, 'goal', goal, 'pain', pain, 'exit', exit, 'weeks', weeks,
          'owner_email', owner_email, 'start_at', {}, 'created_at', {}, 'approved_at', {}, 'approved_by', approved_by, 'ended_at', {}, 'outcome', outcome, 'check_done', check_done)",
        iso("start_at"),
        iso("created_at"),
        iso("approved_at"),
        iso("ended_at")
    )
}
fn shape(r: &Value) -> Value {
    let start = ms_of(&r["start_at"]);
    let weeks = r["weeks"].as_i64().unwrap_or(8);
    json!({
        "id": r["id"], "accountId": r["account_id"], "template": r["template"], "state": r["state"], "goal": r["goal"], "pain": r["pain"],
        "exit": r["exit"], "weeks": weeks, "owner": r["owner_email"], "startAt": r["start_at"], "createdAt": r["created_at"],
        "approvedAt": r["approved_at"], "approvedBy": r["approved_by"], "endedAt": r["ended_at"], "outcome": r["outcome"], "checkDone": r["check_done"],
        "chip": plan::program_chip(r["state"].as_str().unwrap_or(""), start, weeks, now_ms()),
        "week": plan::program_week(start, now_ms()) + 1,
    })
}
async fn row(db: &PgPool, company: &str, id: &str) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar(&format!(
        "select {} from abm_programs where id = $1 and company_id = $2",
        row_sql()
    ))
    .bind(id)
    .bind(company)
    .fetch_optional(db)
    .await?)
}

pub async fn list(db: &PgPool, company: &str, account: Option<&str>) -> Result<Vec<Value>> {
    settle(db, company, None).await?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "select {} from abm_programs where company_id = $1 and ($2::text is null or account_id = $2) order by created_at desc limit 200",
        row_sql()
    ))
    .bind(company)
    .bind(account)
    .fetch_all(db)
    .await?;
    let counts: Vec<(String, String, i64)> = sqlx::query_as("select program_id, status, count(*)::int8 from abm_program_touches where company_id = $1 group by program_id, status")
        .bind(company).fetch_all(db).await?;
    Ok(rows
        .iter()
        .map(|r| {
            let mut o = shape(r);
            let c: serde_json::Map<String, Value> = counts
                .iter()
                .filter(|c| r["id"] == c.0.as_str())
                .map(|c| (c.1.clone(), json!(c.2)))
                .collect();
            o["counts"] = Value::Object(c);
            o
        })
        .collect())
}

/// One program with its touches, the week-4 coverage check and the proposed exit.
pub async fn get(db: &PgPool, company: &str, id: &str) -> Result<Value> {
    settle(db, company, Some(id)).await?;
    let Some(r) = row(db, company, id).await? else {
        return say(404, "Not found");
    };
    let account = sv(&r["account_id"]);
    // row_to_json keeps the columns in Node's order (jsonb would sort them).
    let touches: Vec<Value> = sqlx::query_scalar(&format!(
        "select row_to_json(x) from (select t.id, t.week, t.day, t.channel, t.role, t.person_id as \"personId\", p.name as \"personName\",
           t.owner_email as owner, t.title, t.brief, {} as due, t.status, t.action_id as \"actionId\", t.note, t.edited
           from abm_program_touches t left join abm_people p on p.id = t.person_id where t.program_id = $1 order by t.due_at, t.created_at) x",
        iso("t.due_at")
    ))
    .bind(id)
    .fetch_all(db)
    .await?;
    let ppl = people_of(db, company, &account).await?;
    let a = account_of(db, company, &account).await?;
    let mut engaged: Vec<String> = sqlx::query_scalar("select distinct person_id from abm_signals where company_id = $1 and account_id = $2 and person_id is not null and at >= $3::timestamptz")
        .bind(company).bind(&account).bind(sv(&r["start_at"])).fetch_all(db).await?;
    for p in &ppl {
        if !p["replied_at"].is_null() {
            engaged.push(sv(&p["id"]));
        }
    }
    let mut check = plan::coverage_check(&plan_people(&ppl), &engaged);
    let start = ms_of(&r["start_at"]);
    let stage = sv(&a["stage"]);
    let replied = ppl
        .iter()
        .any(|p| !p["replied_at"].is_null() && ms_of(&p["replied_at"]) >= start);
    let mut exit = plan::propose_exit(stage == "opportunity", replied, &stage);
    let week = plan::program_week(start, now_ms());
    let approved = r["state"] == "approved";
    check["due"] = json!(approved && week >= 3 && r["check_done"] != true);
    exit["due"] = json!(approved && week >= r["weeks"].as_i64().unwrap_or(8) - 1);
    let mut o = shape(&r);
    o["account"] =
        json!({ "id": a["id"], "name": a["name"], "tier": a["tier"], "stage": a["stage"] });
    o["touches"] = json!(touches);
    o["check"] = check;
    o["exitProposal"] = exit;
    Ok(o)
}

/// Review 1: a person approves the plan. Dates move to start today (except touches dated by hand), then due ones run.
pub async fn approve(c: &Ctx, company: &str, by: &str, id: &str) -> Result<Value> {
    let db = &c.db;
    let Some(r) = row(db, company, id).await? else {
        return say(404, "Not found");
    };
    if r["state"] != "draft" {
        return say(409, "This plan is already approved");
    }
    let start = iso_ms(now_ms());
    let mut tx = db.begin().await?;
    sqlx::query("update abm_programs set state = 'approved', approved_by = $3, approved_at = $4::timestamptz, start_at = $4::timestamptz where id = $1 and company_id = $2")
        .bind(id).bind(company).bind(by).bind(&start).execute(&mut *tx).await?;
    sqlx::query("update abm_program_touches set due_at = $2::timestamptz + make_interval(days => week * 7 + day) where program_id = $1 and not edited")
        .bind(id).bind(&start).execute(&mut *tx).await?;
    tx.commit().await?;
    run_due(c, company, Some(id)).await?;
    get(db, company, id).await
}

pub async fn set_state(c: &Ctx, company: &str, id: &str, what: &str) -> Result<Value> {
    let sql = match what {
        "pause" => {
            "update abm_programs set state = 'paused' where id = $1 and company_id = $2 and state = 'approved' returning id"
        }
        "resume" => {
            "update abm_programs set state = 'approved' where id = $1 and company_id = $2 and state = 'paused' returning id"
        }
        _ => {
            "update abm_programs set check_done = true where id = $1 and company_id = $2 returning id"
        }
    };
    let r: Option<String> = sqlx::query_scalar(sql)
        .bind(id)
        .bind(company)
        .fetch_optional(&c.db)
        .await?;
    if r.is_none() {
        return say(409, "Nothing to change");
    }
    if what == "resume" {
        run_due(c, company, Some(id)).await?;
    }
    get(&c.db, company, id).await
}

/// The exit, confirmed by a person: hand to the deal (Opportunity), drop to tier 2, or stop (tier 3).
pub async fn end(db: &PgPool, company: &str, id: &str, outcome: &Value) -> Result<Value> {
    let Some(outcome) = outcome
        .as_str()
        .filter(|o| ["deal", "tier2", "stop"].contains(o))
    else {
        return say(400, "Pick how it ends");
    };
    let acc: Option<String> = sqlx::query_scalar("update abm_programs set state = 'ended', ended_at = now(), outcome = $3 where id = $1 and company_id = $2 and state <> 'ended' returning account_id")
        .bind(id).bind(company).bind(outcome).fetch_optional(db).await?;
    let Some(acc) = acc else {
        return say(409, "Already ended");
    };
    sqlx::query("update abm_actions set status = 'skipped', done_at = now(), error = 'Program ended' where company_id = $1 and id in (select action_id from abm_program_touches where program_id = $2 and action_id is not null) and status in ('writing','waiting_ai','failed','review','open')")
        .bind(company).bind(id).execute(db).await?;
    sqlx::query("update abm_program_touches set status = 'skipped', note = 'Program ended' where program_id = $1 and status in ('planned','blocked','drafted','task')")
        .bind(id).execute(db).await?;
    let sql = match outcome {
        "deal" => {
            "update abm_accounts set manual_stage = 'opportunity' where id = $1 and company_id = $2"
        }
        "tier2" => "update abm_accounts set tier = 2 where id = $1 and company_id = $2",
        _ => "update abm_accounts set tier = 3 where id = $1 and company_id = $2",
    };
    sqlx::query(sql)
        .bind(&acc)
        .bind(company)
        .execute(db)
        .await?;
    super::score::recompute(db, company, Some(&acc)).await?;
    get(db, company, id).await
}

fn date_of(v: &Value) -> Option<i64> {
    js::parse_date(&js::string(v)).map(|x| x as i64)
}

/// Edit one touch inline: date, person, channel, owner, title, or skip. A blocked touch becomes planned again.
pub async fn edit_touch(
    c: &Ctx,
    company: &str,
    program: &str,
    touch: &str,
    b: &Value,
) -> Result<Value> {
    let db = &c.db;
    let t: Option<(String, String)> = sqlx::query_as("select t.status, g.state from abm_program_touches t join abm_programs g on g.id = t.program_id where t.id = $1 and t.program_id = $2 and t.company_id = $3")
        .bind(touch).bind(program).bind(company).fetch_optional(db).await?;
    let Some((status, pstate)) = t else {
        return say(404, "Not found");
    };
    if let Some(skip) = b.get("skip") {
        let skip = js::truthy(skip);
        let ok = if skip {
            ["planned", "blocked"].contains(&status.as_str())
        } else {
            ["skipped", "blocked"].contains(&status.as_str())
        };
        if !ok {
            return say(409, "This touch already ran");
        }
        sqlx::query("update abm_program_touches set status = $2, note = $3 where id = $1")
            .bind(touch)
            .bind(if skip { "skipped" } else { "planned" })
            .bind(skip.then_some("Skipped by you"))
            .execute(db)
            .await?;
        return get(db, company, program).await;
    }
    if !["planned", "blocked"].contains(&status.as_str()) {
        return say(409, "This touch already ran");
    }
    let mut set: Vec<String> = vec![];
    let mut vals: Vec<Option<String>> = vec![];
    let mut add = |col: &str, v: Option<String>, cast: &str| {
        vals.push(v);
        set.push(format!("{col} = ${}{cast}", vals.len() + 1));
    };
    if let Some(d) = b.get("due") {
        let Some(ms) = date_of(d) else {
            return say(400, "Pick a date");
        };
        add("due_at", Some(iso_ms(ms)), "::timestamptz");
    }
    if let Some(ch) = b.get("channel") {
        let ch = ch.as_str().filter(|c| plan::channel_label(c).is_some());
        let Some(ch) = ch else {
            return say(400, "Pick a channel");
        };
        add("channel", Some(ch.into()), "");
    }
    if let Some(o) = b.get("owner") {
        let o = js::slice(js::trim(&js::string(o)), 200).to_lowercase();
        add("owner_email", (!o.is_empty()).then_some(o), "");
    }
    if let Some(t) = b.get("title") {
        add("title", Some(js::slice(js::trim(&js::string(t)), 200)), "");
    }
    if let Some(pid) = b.get("personId") {
        let p: Option<(String, Option<String>)> = if js::truthy(pid) {
            sqlx::query_as("select id, role from abm_people where id = $1 and company_id = $2")
                .bind(js::string(pid))
                .bind(company)
                .fetch_optional(db)
                .await?
        } else {
            None
        };
        if js::truthy(pid) && p.is_none() {
            return say(404, "Person not found");
        }
        add("person_id", p.as_ref().map(|p| p.0.clone()), "");
        if let Some(role) = p.and_then(|p| p.1).filter(|r| !r.is_empty()) {
            add("role", Some(role), "");
        }
    }
    if set.is_empty() {
        return get(db, company, program).await;
    }
    let sql = format!(
        "update abm_program_touches set {}, edited = true, status = 'planned', note = null where id = $1",
        set.join(", ")
    );
    let mut q = sqlx::query(&sql).bind(touch);
    for v in vals {
        q = q.bind(v);
    }
    q.execute(db).await?;
    if pstate == "approved" {
        run_due(c, company, Some(program)).await?;
    }
    get(db, company, program).await
}

pub async fn add_touch(c: &Ctx, company: &str, program: &str, b: &Value) -> Result<Value> {
    let db = &c.db;
    let Some(g) = row(db, company, program).await? else {
        return say(404, "Not found");
    };
    if g["state"] == "ended" {
        return say(409, "This program has ended");
    }
    let channel = b["channel"]
        .as_str()
        .filter(|c| plan::channel_label(c).is_some())
        .unwrap_or("email");
    let due = if b["due"].is_null() {
        Some(now_ms())
    } else {
        date_of(&b["due"])
    };
    let Some(due) = due else {
        return say(400, "Pick a date");
    };
    let p: Option<(String, Option<String>, String)> = if js::truthy(&b["personId"]) {
        sqlx::query_as("select id, role, name from abm_people where id = $1 and company_id = $2")
            .bind(js::string(&b["personId"]))
            .bind(company)
            .fetch_optional(db)
            .await?
    } else {
        None
    };
    let week = (((due - ms_of(&g["start_at"])) as f64) / (7. * 864e5))
        .floor()
        .max(0.) as i32;
    let owner = if !b["owner"].is_null() {
        js::string(&b["owner"])
    } else {
        sv(&g["owner_email"])
    }
    .to_lowercase();
    let title = if b["title"].is_null() {
        format!(
            "{}{}",
            plan::channel_label(channel).unwrap_or(channel),
            p.as_ref().map_or(String::new(), |p| format!(" · {}", p.2))
        )
    } else {
        js::string(&b["title"])
    };
    sqlx::query("insert into abm_program_touches (id, company_id, program_id, week, day, channel, role, person_id, owner_email, title, brief, due_at, edited) values ($1,$2,$3,$4,0,$5,$6,$7,$8,$9,'Added by you',$10::timestamptz,true)")
        .bind(new_id("pt")).bind(company).bind(program).bind(week).bind(channel).bind(p.as_ref().and_then(|p| p.1.clone())).bind(p.as_ref().map(|p| p.0.clone()))
        .bind((!owner.is_empty()).then_some(owner)).bind(js::slice(&title, 200)).bind(iso_ms(due)).execute(db).await?;
    if g["state"] == "approved" {
        run_due(c, company, Some(program)).await?;
    }
    get(db, company, program).await
}

/// Run every due touch of approved programs (one program, or the whole company). One run per company at a time.
pub async fn run_due(c: &Ctx, company: &str, program: Option<&str>) -> Result<i64> {
    let db = &c.db;
    let st = settings::get(db, company).await?;
    let first_owner = settings::strings(&st["owners"]).into_iter().next();
    let mut drafts: Vec<String> = vec![];
    let mut assets: Vec<(String, String, String, Option<String>)> = vec![];
    let mut tx = db.begin().await?;
    sqlx::query("select pg_advisory_xact_lock(hashtext($1))")
        .bind(format!("abm_programs:{company}"))
        .execute(&mut *tx)
        .await?;
    let due: Vec<Value> = sqlx::query_scalar("select to_jsonb(t) || jsonb_build_object('account_id', g.account_id, 'program_owner', g.owner_email) from abm_program_touches t join abm_programs g on g.id = t.program_id
        where t.company_id = $1 and g.state = 'approved' and t.status = 'planned' and t.due_at <= now() and ($2::text is null or t.program_id = $2) order by t.due_at limit 200")
        .bind(company).bind(program).fetch_all(&mut *tx).await?;
    let mut n = 0;
    for t in &due {
        let tid = sv(&t["id"]);
        let channel = sv(&t["channel"]);
        let title = sv(&t["title"]);
        let a: Option<Value> = sqlx::query_scalar(super::plays::ACC_SQL)
            .bind(sv(&t["account_id"]))
            .fetch_optional(&mut *tx)
            .await?;
        macro_rules! mark {
            ($status:expr, $note:expr) => {
                sqlx::query("update abm_program_touches set status = $2, note = $3 where id = $1")
                    .bind(&tid)
                    .bind($status)
                    .bind($note)
                    .execute(&mut *tx)
                    .await?
            };
        }
        let Some(a) = a else {
            mark!("blocked", Some("Account removed".to_owned()));
            continue;
        };
        let mut acc = acc_of(&a);
        acc.stage = "unknown".into();
        if let Some(bl) = account_block(&acc, &st)
            && channel != "page"
        {
            mark!("blocked", Some(bl.to_owned()));
            continue;
        }
        let needs_person = channel != "page" && channel != "ads";
        let p: Option<Value> = match t["person_id"].as_str() {
            Some(pid) => sqlx::query_scalar("select jsonb_build_object('id', id, 'name', name, 'email', email, 'replied', replied_at is not null, 'dnc', dnc, 'left', left_at is not null) from abm_people where id = $1")
                .bind(pid).fetch_optional(&mut *tx).await?,
            None => None,
        };
        if needs_person && p.is_none() {
            let role = if t["role"].is_null() {
                String::new()
            } else {
                sv(&t["role"]).to_lowercase()
            };
            mark!(
                "blocked",
                Some(format!("No one in the {role} role yet · find a person"))
            );
            continue;
        }
        if let Some(p) = &p {
            let name = sv(&p["name"]);
            if p["dnc"] == true {
                mark!("blocked", Some(format!("{name} is on do not contact")));
                continue;
            }
            if p["left"] == true {
                mark!("blocked", Some(format!("{name} left the company")));
                continue;
            }
            if p["replied"] == true {
                mark!(
                    "skipped",
                    Some(format!("{name} replied · touches stopped for them"))
                );
                continue;
            }
        }
        let owner = t["owner_email"]
            .as_str()
            .or(t["program_owner"].as_str())
            .map(str::to_owned)
            .or_else(|| acc.owner_email.clone())
            .or_else(|| first_owner.clone());
        if plan::is_draft_channel(&channel) {
            let p = p.as_ref().expect("person");
            if !js::truthy(&p["email"]) {
                mark!("blocked", Some(format!("No email for {}", sv(&p["name"]))));
                continue;
            }
            let busy: Option<i32> = sqlx::query_scalar("select 1 from abm_actions where company_id = $1 and person_id = $2 and kind = 'email' and status = any($3) limit 1")
                .bind(company).bind(sv(&p["id"])).bind(&ACTIVE[..]).fetch_optional(&mut *tx).await?;
            if busy.is_some() {
                sqlx::query("update abm_program_touches set note = 'Waits for the earlier draft to them' where id = $1")
                    .bind(&tid).execute(&mut *tx).await?;
                continue;
            }
        }
        if needs_person && cap_hit(db, company, &acc.id, &st).await? {
            sqlx::query("update abm_program_touches set note = $2 where id = $1")
                .bind(&tid)
                .bind(format!(
                    "Weekly cap ({}) · goes out next week",
                    js::string(&st["weeklyCap"])
                ))
                .execute(&mut *tx)
                .await?;
            continue;
        }
        let pid = p.as_ref().map(|p| sv(&p["id"]));
        let short = js::slice(&title, 300);
        if channel == "page" || channel == "ads" {
            mark!(
                "done",
                Some(
                    if channel == "page" {
                        "Making the page version"
                    } else {
                        "Adding them to ads"
                    }
                    .to_owned()
                )
            );
            assets.push((tid.clone(), channel.clone(), acc.id.clone(), owner.clone()));
            sqlx::query("insert into abm_runs (id, company_id, play, account_id, person_id, outcome, reason, at) values ($1,$2,'program',$3,null,'done',$4,now())")
                .bind(new_id("rn")).bind(company).bind(&acc.id).bind(&short).execute(&mut *tx).await?;
            n += 1;
            continue;
        }
        let id = new_id("ax");
        if plan::is_draft_channel(&channel) {
            let p = p.as_ref().expect("person");
            let angle = json!({ "angle": format!("{} ({}, part of a 1:1 program)", sv(&t["brief"]), channel.replacen('-', " ", 1)) });
            sqlx::query("insert into abm_actions (id, company_id, account_id, person_id, play, kind, status, owner_email, to_email, body) values ($1,$2,$3,$4,'program','email','writing',$5,$6,$7)")
                .bind(&id).bind(company).bind(&acc.id).bind(&pid).bind(&owner).bind(p["email"].as_str()).bind(format!("angle:{angle}"))
                .execute(&mut *tx).await?;
            mark!("drafted", None::<String>);
            sqlx::query("update abm_program_touches set action_id = $2 where id = $1")
                .bind(&tid)
                .bind(&id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("insert into abm_runs (id, company_id, play, account_id, person_id, outcome, reason, at) values ($1,$2,'program',$3,$4,'drafted',$5,now())")
                .bind(new_id("rn")).bind(company).bind(&acc.id).bind(&pid).bind(&short).execute(&mut *tx).await?;
            drafts.push(id);
        } else {
            sqlx::query("insert into abm_actions (id, company_id, account_id, person_id, play, kind, status, subject, body, owner_email, via) values ($1,$2,$3,$4,'program','task','open',$5,$6,$7,'board')")
                .bind(&id).bind(company).bind(&acc.id).bind(&pid).bind(&title).bind(sv(&t["brief"])).bind(&owner)
                .execute(&mut *tx).await?;
            mark!("task", None::<String>);
            sqlx::query("update abm_program_touches set action_id = $2 where id = $1")
                .bind(&tid)
                .bind(&id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("insert into abm_runs (id, company_id, play, account_id, person_id, outcome, reason, at) values ($1,$2,'program',$3,$4,'task',$5,now())")
                .bind(new_id("rn")).bind(company).bind(&acc.id).bind(&pid).bind(&short).execute(&mut *tx).await?;
        }
        n += 1;
    }
    tx.commit().await?;
    for id in drafts {
        super::enqueue(
            db,
            "abm_draft",
            json!({ "id": id }),
            Some(format!("abm_draft:{id}")),
        )
        .await?;
    }
    for (tid, channel, account, owner) in assets {
        run_asset_touch(c, company, &tid, &channel, &account, owner.as_deref()).await?;
    }
    Ok(n)
}

/// A program's page or ads touch: the page version, or the account added to LinkedIn ads (1:1 or its cluster).
async fn run_asset_touch(
    c: &Ctx,
    company: &str,
    touch: &str,
    channel: &str,
    account: &str,
    owner: Option<&str>,
) -> Result<()> {
    let r: std::result::Result<String, String> = if channel == "page" {
        match &c.page {
            Some(h) => {
                let user = user_id_for(&c.db, company, owner).await;
                h(company.to_owned(), user, account.to_owned()).await
            }
            None => Err("Page versions aren't on this server yet".into()),
        }
    } else {
        match &c.li {
            Some(li) => add_account_to_ads(li, company, owner.unwrap_or("program"), account)
                .await
                .map_err(|e| e.message()),
            None => Err("LinkedIn isn't set up on this server".into()),
        }
    };
    let (status, note) = match r {
        Ok(n) => ("done", n),
        Err(e) => ("blocked", js::slice(&e, 200)),
    };
    sqlx::query("update abm_program_touches set status = $2, note = $3 where id = $1")
        .bind(touch)
        .bind(status)
        .bind(note)
        .execute(&c.db)
        .await?;
    Ok(())
}

/// Node `addAccountToAds`: reach, then a 1:1 draft for 300+ or the cluster; the note for the touch.
pub async fn add_account_to_ads(
    li: &crate::abm_linkedin::Li,
    company: &str,
    by: &str,
    account: &str,
) -> crate::abm_linkedin::R<String> {
    use crate::abm_linkedin::Fail;
    let r = li.reach(company, &[account.to_owned()], false).await?;
    let Some(r) = r.first() else {
        return Err(Fail::abm(404, "That account isn't in ABM"));
    };
    let out = li
        .apply_ads(company, by, &[(account.to_owned(), r["mode"] == "one")])
        .await?;
    let Some(c) = out["made"].get(0) else {
        return Err(Fail::abm(
            422,
            out["failed"][0]["why"]
                .as_str()
                .unwrap_or("Couldn't add it to ads"),
        ));
    };
    let name = sv(&c["name"]);
    Ok(if c["kind"] == "one" {
        format!("Draft 1:1 campaign “{name}” · approve it in Ads")
    } else {
        format!(
            "In the cluster “{name}” ({} companies) · approve it in Ads",
            js::string(&c["companies"])
        )
    })
}

/// The worker: every company with ABM, every 15 minutes.
pub async fn tick_all(c: &Ctx) -> Result<i64> {
    let mut n = 0;
    for co in abm_companies(&c.db).await? {
        let r = async {
            settle(&c.db, &co, None).await?;
            run_due(c, &co, None).await
        };
        match r.await {
            Ok(k) => n += k,
            Err(e) => eprintln!("abm programs {co}: {e}"),
        }
    }
    Ok(n)
}

/// Every company with ABM switched on and at least one target account (Node `abmCompanies`).
pub async fn abm_companies(db: &PgPool) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "select distinct a.company_id from abm_accounts a left join workspaces w on w.id::text = a.company_id
          where a.excluded is distinct from 'removed' and (w.id is null or not w.paused)",
    )
    .fetch_all(db)
    .await?)
}

impl From<crate::abm_linkedin::Fail> for Error {
    fn from(e: crate::abm_linkedin::Fail) -> Self {
        if e.is_abm() {
            Error::Say(e.status(), e.message(), e.abm_code().to_owned())
        } else {
            Error::Other(e.message())
        }
    }
}

/// The nightly score (Node `score.recomputeAll`): every ABM company, one failing doesn't stop the rest.
pub async fn recompute_all(db: &PgPool) -> Result<usize> {
    let cos = abm_companies(db).await?;
    for co in &cos {
        if let Err(e) = super::score::recompute(db, co, None).await {
            eprintln!("abm score {co}: {e}");
        }
    }
    Ok(cos.len())
}
