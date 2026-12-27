//! Named budgets (the app's lib/server/budgets.ts): monthly limits in dollars for some people (or everyone)
//! and some areas (or everything), "Everything else" last. The Spend screen reads and changes them through
//! `/api/budgets`; a person can ask an admin for more, and pick which budget an area's runs pay from. Limits reset on
//! the 1st, New York time. The spending guard holds every charge to them (`gtm_engine::budgets`). Credits are the ledger's unit: 1 credit = CREDIT_USD (default $0.01).

use crate::toolkit::js;
use chrono::Utc;
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Row};

use super::{Error, R};

/// Dollars per credit (CREDIT_USD, default 0.01).
pub fn credit_usd() -> f64 {
    std::env::var("CREDIT_USD")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.01)
}
/// `Math.round(n * 100) / 100`.
pub fn round2(n: f64) -> f64 {
    js::round(n * 100.) / 100.
}

use gtm_engine::budgets as guard;
/// The month, who pays and what counts as spent: the spending guard's own, so the screen shows what it holds.
pub use gtm_engine::budgets::{Budget, month_name, ny_month_start, ny_period, resets_on};

/// A new budget id, as the app makes them (`bud_` + base-36 time + 5 random).
fn rid() -> String {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).expect("the system random number source failed");
    format!(
        "bud_{}{}",
        radix36(Utc::now().timestamp_millis() as u64),
        &format!("{:0>8}", radix36(u64::from_le_bytes(b)))[..5]
    )
}
fn radix36(mut n: u64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = vec![];
    loop {
        out.push(D[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

trait Shown {
    fn base(&self) -> Map<String, Value>;
}
impl Shown for Budget {
    /// The app's `Budget` object, keys in its order.
    fn base(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("id".into(), json!(self.id));
        m.insert("name".into(), json!(self.name));
        m.insert(
            "limitUsd".into(),
            self.limit_usd.map_or(Value::Null, js::jnum),
        );
        m.insert("alertPct".into(), js::jnum(self.alert_pct));
        m.insert("everyone".into(), json!(self.everyone));
        m.insert("people".into(), json!(self.people));
        m.insert("areas".into(), json!(self.areas));
        m.insert("isDefault".into(), json!(self.is_default));
        m.insert(
            "adCapUsd".into(),
            self.ad_cap_usd.map_or(Value::Null, js::jnum),
        );
        m.insert("paused".into(), json!(self.paused));
        m.insert("catchAll".into(), json!(self.catch_all));
        m
    }
}

/// "Everything else": every company has one (everyone, everything, no limit unless an admin sets one).
pub async fn ensure_catch_all(db: &PgPool, company: &str) -> R<String> {
    let q = "select id from spend_budgets where company_id = $1::uuid and catch_all";
    if let Some(id) = sqlx::query_scalar::<_, String>(q)
        .bind(company)
        .fetch_optional(db)
        .await?
    {
        return Ok(id);
    }
    sqlx::query("insert into spend_budgets (id, company_id, name, catch_all) values ($1, $2::uuid, 'Everything else', true) on conflict do nothing")
        .bind(rid())
        .bind(company)
        .execute(db)
        .await?;
    Ok(sqlx::query_scalar(q).bind(company).fetch_one(db).await?)
}

/// The company's budgets (not deleted), named ones first by age, Everything else last.
pub async fn budgets_of(db: &PgPool, company: &str) -> R<Vec<Budget>> {
    ensure_catch_all(db, company).await?;
    let mut c = db.acquire().await?;
    guard::budgets_in(&mut c, co(company)?)
        .await
        .map_err(db_err)
}
fn db_err(e: gtm_engine::Error) -> Error {
    match e {
        gtm_engine::Error::Database(e) => Error::Db(e),
        e => Error::Other(e.to_string()),
    }
}
fn co(company: &str) -> R<uuid::Uuid> {
    uuid::Uuid::parse_str(company).map_err(|e| Error::Bad(e.to_string()))
}

/// A budget with this month's numbers: spent, given once, left and percent used.
#[derive(Debug, Clone)]
pub struct View {
    pub b: Budget,
    pub spent: f64,
    pub extra: f64,
    pub left: Option<f64>,
    pub pct: Option<f64>,
}
impl View {
    pub fn json(&self) -> Value {
        let mut m = self.b.base();
        m.insert("spentUsd".into(), js::jnum(self.spent));
        m.insert("extraUsd".into(), js::jnum(self.extra));
        m.insert("leftUsd".into(), self.left.map_or(Value::Null, js::jnum));
        m.insert("pct".into(), self.pct.map_or(Value::Null, js::jnum));
        Value::Object(m)
    }
}
pub async fn view(db: &PgPool, b: &Budget) -> R<View> {
    let mut c = db.acquire().await?;
    let spent = guard::spent_in(&mut c, b, credit_usd())
        .await
        .map_err(db_err)?;
    let extra = guard::extra_in(&mut c, &b.id).await.map_err(db_err)?;
    let cap = b.limit_usd.map(|l| l + extra);
    Ok(View {
        b: b.clone(),
        spent: round2(spent),
        extra,
        left: cap.map(|c| round2((c - spent).max(0.))),
        pct: cap
            .filter(|c| *c != 0.)
            .map(|c| js::round((spent / c) * 100.).min(100.)),
    })
}
pub async fn list_budgets(db: &PgPool, company: &str) -> R<Vec<View>> {
    let mut out = vec![];
    for b in budgets_of(db, company).await? {
        out.push(view(db, &b).await?);
    }
    Ok(out)
}

/// The email a ledger user id belongs to in this company, or None for the engine and the system.
pub async fn email_of(db: &PgPool, company: &str, user: &str) -> Option<String> {
    let mut c = db.acquire().await.ok()?;
    guard::email_in(&mut c, co(company).ok()?, user)
        .await
        .ok()
        .flatten()
}

/// The budgets a person can pay from for an area, best first: their pick, their default, the most specific,
/// Everything else last. Paused ones can't be picked.
pub async fn options_for(
    db: &PgPool,
    company: &str,
    email: Option<&str>,
    area: &str,
) -> R<Vec<Budget>> {
    Ok(ranked_for(db, company, email, area)
        .await?
        .into_iter()
        .filter(|b| !b.paused)
        .collect())
}
/// [`options_for`] with the paused ones kept in their place: the first is the one a run pays from now (a paused one
/// stops it).
async fn ranked_for(db: &PgPool, company: &str, email: Option<&str>, area: &str) -> R<Vec<Budget>> {
    let all = budgets_of(db, company).await?;
    let mut c = db.acquire().await?;
    guard::ranked(&mut c, co(company)?, &all, email, area)
        .await
        .map_err(db_err)
}

fn refuse(msg: &str) -> Error {
    Error::Bad(msg.into())
}

fn num_or_null(v: &Value) -> Option<f64> {
    if v.is_null() || js::string(v).is_empty() {
        None
    } else {
        Some(js::to_number(v))
    }
}

/// Save (or add) a budget from the Spend screen's form. Everything else keeps its name, everyone and every area.
pub async fn save_budget(db: &PgPool, company: &str, b: &Value) -> R<Value> {
    let name = js::slice(js::trim(&js::string(&b["name"])), 60);
    let name = if b["name"].is_null() {
        String::new()
    } else {
        name
    };
    let id_in = js::truthy(&b["id"]).then(|| js::string(&b["id"]));
    let ex_catch: Option<bool> = match &id_in {
        Some(id) => {
            sqlx::query_scalar(
                "select catch_all from spend_budgets where id = $1 and company_id = $2::uuid",
            )
            .bind(id)
            .bind(company)
            .fetch_optional(db)
            .await?
        }
        None => None,
    };
    let catch_all = ex_catch == Some(true);
    if name.is_empty() && !catch_all {
        return Err(refuse("Name the budget"));
    }
    let lim = num_or_null(&b["limitUsd"]);
    if lim.is_some_and(|l| l.is_nan() || l < 0.) {
        return Err(refuse("The limit is a dollar amount"));
    }
    let alert_in = if b["alertPct"].is_null() {
        80.
    } else {
        js::to_number(&b["alertPct"])
    };
    let alert = js::round(alert_in).clamp(10., 100.);
    let alert = if alert.is_nan() { 10. } else { alert };
    let areas: Vec<String> = b["areas"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(js::string)
                .filter(|a| !a.is_empty() && a.chars().all(|c| c.is_ascii_lowercase()))
                .take(12)
                .collect()
        })
        .unwrap_or_default();
    let mut people: Vec<String> = vec![];
    for e in b["people"].as_array().into_iter().flatten() {
        let e = js::trim(&js::string(e)).to_lowercase();
        if e.contains('@') && !people.contains(&e) {
            people.push(e);
        }
    }
    let everyone = js::truthy(&b["everyone"]);
    if !everyone && people.is_empty() && !catch_all {
        return Err(refuse("Pick who can use it, or Everyone"));
    }
    let ad = num_or_null(&b["adCapUsd"]).map(|a| a.max(0.));
    let mut tx = db.begin().await?;
    let id = match (ex_catch, id_in) {
        (Some(true), Some(id)) => {
            sqlx::query("update spend_budgets set limit_usd = $2, alert_pct = $3 where id = $1")
                .bind(&id)
                .bind(lim)
                .bind(alert as i32)
                .execute(&mut *tx)
                .await?;
            id
        }
        (Some(false), Some(id)) => {
            sqlx::query("update spend_budgets set name = $2, limit_usd = $3, alert_pct = $4, everyone = $5, areas = $6, is_default = $7, ad_cap_usd = $8 where id = $1")
                .bind(&id).bind(&name).bind(lim).bind(alert as i32).bind(everyone).bind(&areas)
                .bind(js::truthy(&b["isDefault"])).bind(ad)
                .execute(&mut *tx).await?;
            id
        }
        _ => {
            let id = rid();
            sqlx::query("insert into spend_budgets (id, company_id, name, limit_usd, alert_pct, everyone, areas, is_default, ad_cap_usd) values ($1,$2::uuid,$3,$4,$5,$6,$7,$8,$9)")
                .bind(&id).bind(company).bind(&name).bind(lim).bind(alert as i32).bind(everyone).bind(&areas)
                .bind(js::truthy(&b["isDefault"])).bind(ad)
                .execute(&mut *tx).await?;
            id
        }
    };
    if !catch_all {
        sqlx::query("delete from budget_people where budget_id = $1")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        if !everyone {
            for e in &people {
                sqlx::query("insert into budget_people (budget_id, email) values ($1,$2) on conflict do nothing")
                    .bind(&id)
                    .bind(e)
                    .execute(&mut *tx)
                    .await?;
            }
        }
    }
    tx.commit().await?;
    guard::changed(company, Some(&id), None);
    Ok(json!({ "id": id }))
}

pub async fn pause_budget(db: &PgPool, company: &str, id: &str, paused: bool) -> R<()> {
    sqlx::query("update spend_budgets set paused = $3 where id = $1 and company_id = $2::uuid and not catch_all")
        .bind(id)
        .bind(company)
        .bind(paused)
        .execute(db)
        .await?;
    guard::changed(company, Some(id), None);
    Ok(())
}

/// Delete a budget: its open holds move to Everything else (what it already spent stays in History).
pub async fn delete_budget(db: &PgPool, company: &str, id: &str) -> R<()> {
    let ca = ensure_catch_all(db, company).await?;
    let mut tx = db.begin().await?;
    // The holds first, then the budget: the order the spending guard takes them in, so neither waits on the other.
    sqlx::query("select id from ledger where budget_id = $1 and company_id = $2::uuid and status = 'reserved' order by id for update")
        .bind(id)
        .bind(company)
        .execute(&mut *tx)
        .await?;
    let r: Option<String> = sqlx::query_scalar("update spend_budgets set deleted_at = now() where id = $1 and company_id = $2::uuid and not catch_all returning id")
        .bind(id)
        .bind(company)
        .fetch_optional(&mut *tx)
        .await?;
    if r.is_none() {
        return Err(refuse("Everything else can't be deleted"));
    }
    sqlx::query("update ledger set budget_id = $2 where budget_id = $1 and status = 'reserved'")
        .bind(id)
        .bind(&ca)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from budget_prefs where budget_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    guard::changed(company, Some(id), None);
    Ok(())
}

/// An email the caller sends (to, subject, text).
pub type Mail = (Vec<String>, String, String);
fn money(n: f64) -> String {
    if n.fract() != 0. {
        format!("${}", js::to_fixed(n, 2))
    } else {
        format!("${}", js::to_fixed(n, 0))
    }
}

/// The people of a company (the app's `peopleOf`): memberships first, then the older members list; one per email.
pub async fn people_of(db: &PgPool, company: &str) -> Vec<(String, String, String)> {
    let rows = sqlx::query("select lower(u.email) as email, u.name, m.role, 1 as pri from memberships m join users u on u.id = m.user_id where m.scope = 'company' and m.scope_id = $1::uuid
        union all select lower(email), name, role, 2 from members where workspace_id = $1::uuid order by pri")
        .bind(company)
        .fetch_all(db)
        .await
        .unwrap_or_default();
    let mut out: Vec<(String, String, String)> = vec![];
    for r in rows {
        let email: String = r.get("email");
        if out.iter().any(|(e, _, _)| *e == email) {
            continue;
        }
        let name = r
            .get::<Option<String>, _>("name")
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| email.split('@').next().unwrap_or("").to_owned());
        out.push((email, name, r.get("role")));
    }
    out
}
/// Owners and admins (who answer budget asks and get its emails).
pub async fn admins_of(db: &PgPool, company: &str) -> Vec<String> {
    people_of(db, company)
        .await
        .into_iter()
        .filter(|(_, _, r)| r == "owner" || r == "admin")
        .map(|(e, _, _)| e)
        .collect()
}

/// "Ask for more": the request, and the email to the company's owners and admins.
#[allow(clippy::too_many_arguments)]
pub async fn ask_for_more(
    db: &PgPool,
    company: &str,
    email: &str,
    name: &str,
    budget_id: &str,
    amount: f64,
    why: &str,
    app_url: &str,
) -> R<(Value, Option<Mail>)> {
    let b: Option<String> = sqlx::query_scalar("select id from spend_budgets where id = $1 and company_id = $2::uuid and deleted_at is null")
        .bind(budget_id)
        .bind(company)
        .fetch_optional(db)
        .await?;
    if b.is_none() {
        return Err(refuse("That budget is gone"));
    }
    let amt = js::round(amount * 100.) / 100.;
    if amt.is_nan() || amt <= 0. {
        return Err(refuse("Say how much more"));
    }
    let id = format!("breq_{}", radix36(Utc::now().timestamp_millis() as u64));
    sqlx::query("insert into budget_requests (id, company_id, budget_id, email, name, amount_usd, why) values ($1,$2::uuid,$3,$4,$5,$6,$7)")
        .bind(&id)
        .bind(company)
        .bind(budget_id)
        .bind(email)
        .bind(js::slice(name, 80))
        .bind(amt)
        .bind(js::slice(js::trim(why), 300))
        .execute(db)
        .await?;
    let mail = request_email(
        db,
        company,
        name,
        email,
        budget_id,
        amt,
        js::trim(why),
        app_url,
    )
    .await
    .ok()
    .flatten();
    Ok((json!({ "id": id }), mail))
}

#[allow(clippy::too_many_arguments)]
async fn request_email(
    db: &PgPool,
    company: &str,
    name: &str,
    email: &str,
    budget_id: &str,
    amount: f64,
    why: &str,
    app_url: &str,
) -> R<Option<Mail>> {
    let Some(b) = list_budgets(db, company)
        .await?
        .into_iter()
        .find(|x| x.b.id == budget_id)
    else {
        return Ok(None);
    };
    let me = email.to_lowercase();
    let admins: Vec<String> = admins_of(db, company)
        .await
        .into_iter()
        .filter(|e| *e != me)
        .collect();
    if admins.is_empty() {
        return Ok(None);
    }
    let who = if name.is_empty() { email } else { name };
    let cap = b.b.limit_usd.unwrap_or(0.) + b.extra;
    let subject = format!("{who} asks {} more on {}", money(amount), b.b.name);
    let quote = if why.is_empty() {
        String::new()
    } else {
        format!("\n\n“{why}”")
    };
    let of = if b.b.limit_usd.is_some() {
        format!(" of {}", money(cap))
    } else {
        String::new()
    };
    let text = format!(
        "{subject}.{quote}\n\n{}: {}{of} this month. It resets {}.\n\nGive it once, raise the limit or decline: {app_url}/agent?settings=wallet",
        b.b.name,
        money(b.spent),
        resets_on(Utc::now())
    );
    Ok(Some((admins, subject, text)))
}

/// Give once (this month only), raise the limit, or decline; then the answer to the person who asked.
pub async fn decide(
    db: &PgPool,
    company: &str,
    by: &str,
    request_id: &str,
    choice: &str,
    note: &str,
    app_url: &str,
) -> R<(Value, Option<Mail>)> {
    let mut tx = db.begin().await?;
    let r = sqlx::query("select budget_id, amount_usd::float8 as amount, state from budget_requests where id = $1 and company_id = $2::uuid for update")
        .bind(request_id)
        .bind(company)
        .fetch_optional(&mut *tx)
        .await?;
    let Some(r) = r.filter(|r| r.get::<String, _>("state") == "asked") else {
        return Err(refuse("That request was already answered"));
    };
    let budget: String = r.get("budget_id");
    let amount: f64 = r.get("amount");
    if choice == "give" {
        sqlx::query("insert into budget_extras (budget_id, period, extra_usd) values ($1,$2,$3) on conflict (budget_id, period) do update set extra_usd = budget_extras.extra_usd + $3")
            .bind(&budget).bind(ny_period(Utc::now())).bind(amount)
            .execute(&mut *tx).await?;
    }
    if choice == "raise" {
        sqlx::query(
            "update spend_budgets set limit_usd = coalesce(limit_usd, 0) + $2 where id = $1",
        )
        .bind(&budget)
        .bind(amount)
        .execute(&mut *tx)
        .await?;
    }
    let state = match choice {
        "give" => "given",
        "raise" => "raised",
        _ => "declined",
    };
    sqlx::query("update budget_requests set state = $2, note = $3, decided_by = $4, decided_at = now() where id = $1")
        .bind(request_id)
        .bind(state)
        .bind(js::slice(note, 300))
        .bind(by)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    if choice == "give" || choice == "raise" {
        guard::changed(company, Some(&budget), None);
    }
    let mail = answer_email(db, company, request_id, app_url)
        .await
        .ok()
        .flatten();
    Ok((json!({ "state": choice }), mail))
}

async fn answer_email(
    db: &PgPool,
    company: &str,
    request_id: &str,
    app_url: &str,
) -> R<Option<Mail>> {
    let Some(r) = sqlx::query("select r.email, r.state, r.note, r.amount_usd::float8 as amount, b.name as budget_name from budget_requests r join spend_budgets b on b.id = r.budget_id where r.id = $1 and r.company_id = $2::uuid")
        .bind(request_id)
        .bind(company)
        .fetch_optional(db)
        .await?
    else {
        return Ok(None);
    };
    let email: String = r.get("email");
    let state: String = r.get("state");
    if email.is_empty() || state == "asked" {
        return Ok(None);
    }
    let amt = money(r.get("amount"));
    let name: String = r.get("budget_name");
    let note: String = r.get("note");
    let now = Utc::now();
    let subject = match state.as_str() {
        "given" => format!("{amt} more on {name} for {}", month_name(now)),
        "raised" => format!("{name} is now {amt} higher every month"),
        _ => format!("Your ask for {amt} more on {name} was declined"),
    };
    let quote = if note.is_empty() {
        String::new()
    } else {
        format!("\n\n“{note}”")
    };
    let tail = if state == "declined" {
        format!("\n\n{name} resets {}.", resets_on(now))
    } else {
        "\n\nRuns that stopped can be started again.".into()
    };
    let text = format!("{subject}.{quote}{tail}\n\n{app_url}/agent");
    Ok(Some((vec![email], subject, text)))
}

/// Open requests, oldest first: every column of the request (as the app's `r.*`) and the budget's name.
pub async fn open_requests(db: &PgPool, company: &str) -> R<Vec<Value>> {
    let iso = crate::abm::iso;
    let q = format!(
        "select json_build_object('id', r.id, 'company_id', r.company_id, 'budget_id', r.budget_id, 'email', r.email, 'name', r.name, 'amount_usd', r.amount_usd::text, 'why', r.why, 'state', r.state, 'note', r.note, 'decided_by', r.decided_by, 'created_at', {}, 'decided_at', {}, 'budget_name', b.name) from budget_requests r join spend_budgets b on b.id = r.budget_id where r.company_id = $1::uuid and r.state = 'asked' order by r.created_at",
        iso("r.created_at"),
        iso("r.decided_at")
    );
    Ok(sqlx::query_scalar(&q).bind(company).fetch_all(db).await?)
}

/// What a person's run in an area pays from now, and what else they could pick.
pub async fn pay_from(db: &PgPool, company: &str, user: &str, area: &str) -> R<Value> {
    let email = email_of(db, company, user).await;
    let opts = options_for(db, company, email.as_deref(), area).await?;
    let mut views = vec![];
    for b in &opts {
        views.push(view(db, b).await?);
    }
    let named = budgets_of(db, company).await?.iter().any(|b| !b.catch_all);
    let now = match ranked_for(db, company, email.as_deref(), area)
        .await?
        .first()
    {
        Some(b) => view(db, b).await?.json(),
        None => Value::Null,
    };
    Ok(json!({
        "budget": now,
        "options": views.iter().map(|v| json!({ "id": v.b.id, "name": v.b.name, "leftUsd": v.left.map_or(Value::Null, js::jnum) })).collect::<Vec<_>>(),
        "named": named,
    }))
}
pub async fn set_pay_from(
    db: &PgPool,
    company: &str,
    user: &str,
    area: &str,
    budget_id: &str,
) -> R<()> {
    let Some(email) = email_of(db, company, user).await else {
        return Err(refuse("Sign in to pick a budget"));
    };
    let ok = options_for(db, company, Some(&email), area)
        .await?
        .iter()
        .any(|b| b.id == budget_id);
    if !ok {
        return Err(refuse("You can't use that budget here"));
    }
    sqlx::query("insert into budget_prefs (company_id, email, area, budget_id) values ($1::uuid,$2,$3,$4) on conflict (company_id, email, area) do update set budget_id = $4")
        .bind(company).bind(&email).bind(guard::area_key(area)).bind(budget_id)
        .execute(db).await?;
    guard::changed(company, None, Some(&email));
    Ok(())
}

/// What waits on Home. Admins: open requests and budgets past their alert. People: their own budgets past the alert.
/// (The wallet line is the hosted product's; the wallet is off here.)
pub async fn budget_turn(db: &PgPool, company: &str, user: &str, admin: bool) -> R<Value> {
    let email = email_of(db, company, user).await;
    let all = list_budgets(db, company).await?;
    let alerts: Vec<Value> = all
        .iter()
        .filter(|v| {
            v.pct.is_some_and(|p| p >= v.b.alert_pct)
                && (admin
                    || v.b.everyone
                    || email
                        .as_ref()
                        .is_some_and(|e| v.b.people.iter().any(|p| p == e)))
        })
        .map(|v| {
            let pct = v.pct.unwrap_or(0.);
            json!({ "id": v.b.id, "name": v.b.name, "pct": js::jnum(pct), "spentUsd": js::jnum(v.spent), "capUsd": js::jnum(v.b.limit_usd.unwrap_or(0.) + v.extra), "full": pct >= 100., "areas": v.b.areas })
        })
        .collect();
    let mut requests = vec![];
    if admin {
        for r in open_requests(db, company).await? {
            let bid = js::string(&r["budget_id"]);
            let name = if js::truthy(&r["name"]) {
                r["name"].clone()
            } else {
                r["email"].clone()
            };
            requests.push(json!({
                "id": r["id"], "name": name, "budget": r["budget_name"],
                "amountUsd": js::jnum(js::to_number(&r["amount_usd"])), "why": r["why"],
                "areas": all.iter().find(|v| v.b.id == bid).map(|v| v.b.areas.clone()).unwrap_or_default(),
            }));
        }
    }
    // Days until the limits reset: from now to the New York month start nearest the 15th of next month.
    let now = Utc::now();
    let (y, m) = (now.format("%Y"), now.format("%m"));
    let (y, m): (i32, u32) = (
        y.to_string().parse().unwrap_or(2026),
        m.to_string().parse().unwrap_or(1),
    );
    let mid = chrono::NaiveDate::from_ymd_opt(
        if m == 12 { y + 1 } else { y },
        if m == 12 { 1 } else { m + 1 },
        15,
    )
    .and_then(|d| d.and_hms_opt(0, 0, 0))
    .map(|d| d.and_utc())
    .unwrap_or(now);
    let days =
        ((ny_month_start(mid).timestamp_millis() - now.timestamp_millis()) as f64 / 864e5).ceil();
    Ok(
        json!({ "alerts": alerts, "requests": requests, "wallet": null, "daysLeft": js::jnum(days) }),
    )
}

/// Work's cards for budgets at their alert level and for used-up ones: each once a month per budget (the id
/// says which month; one a person handled stays handled). Holds still open don't count here: a run that ends up costing
/// less than it held must not leave a wrong card. A card whose budget got more room, or whose month is over, closes by
/// itself. The worker calls this every minute.
pub async fn note_levels(db: &PgPool) -> R<()> {
    let companies: Vec<String> = sqlx::query_scalar(
        "select company_id::text from spend_budgets where limit_usd > 0 and deleted_at is null
          union select company_id::text from needs_attention where id like 'budget:%' and grp <> 'done'",
    )
    .fetch_all(db)
    .await?;
    for company in companies {
        if let Err(e) = note_levels_of(db, &company).await {
            eprintln!("gtm worker: budget cards for {company}: {e}");
        }
    }
    Ok(())
}
async fn note_levels_of(db: &PgPool, company: &str) -> R<()> {
    let now = Utc::now();
    let (month, resets) = (month_name(now), resets_on(now));
    let mut open = vec![];
    for v in list_budgets(db, company).await? {
        let cap = v.b.limit_usd.map_or(0., |l| l + v.extra);
        if cap <= 0. {
            continue;
        }
        let held: f64 = sqlx::query_scalar(
            "select coalesce(sum(credits), 0)::float8 from ledger where company_id = $1::uuid and status = 'reserved'
               and (budget_id = $2 or ($3 and budget_id is null))",
        )
        .bind(company)
        .bind(&v.b.id)
        .bind(v.b.catch_all)
        .fetch_one(db)
        .await?;
        let pct = js::round((v.spent - held * credit_usd()).max(0.) / cap * 100.).min(100.);
        let name = if v.b.catch_all || v.b.name.to_lowercase().ends_with("budget") {
            v.b.name.clone()
        } else {
            format!("{} budget", v.b.name)
        };
        let (level, urgent, title, sub) = if pct >= 100. {
            (
                "used",
                Some("money"),
                format!("{name} is used up for {month}"),
                format!(
                    "What pays from it stops until it resets {resets}, or an admin raises its limit."
                ),
            )
        } else if v.b.alert_pct > 0. && pct >= v.b.alert_pct {
            (
                "alert",
                None,
                format!("{name} has used {pct}% of its limit for {month}"),
                format!("It resets {resets}. An admin can raise its limit."),
            )
        } else {
            continue;
        };
        let id = format!("budget:{}:{}:{level}", v.b.id, ny_period(now));
        sqlx::query("insert into needs_attention (company_id, id, agent, grp, urgent, title, sub, primary_action, action, source) values ($1::uuid, $2, 'chief', 'needs', $3, $4, $5, $6, $7, 'budget') on conflict do nothing")
            .bind(company)
            .bind(&id)
            .bind(urgent)
            .bind(title)
            .bind(sub)
            .bind(json!({ "label": "Got it" }))
            .bind(json!({ "kind": "done", "say": "Got it" }))
            .execute(db)
            .await?;
        open.push(id);
    }
    sqlx::query("update needs_attention set grp = 'done', done_at = now(), urgent = null, primary_action = null where company_id = $1::uuid and id like 'budget:%' and grp <> 'done' and id <> all($2)")
        .bind(company)
        .bind(&open)
        .execute(db)
        .await?;
    Ok(())
}

/// The company's wallet this month (the app's `balance`, lib/server/credits.ts), in credits. Reading it makes the
/// wallet row when missing (5,000 credits in the demo, none live) and adds a monthly grant once a month.
#[derive(Debug, Clone, Copy)]
pub struct Balance {
    pub balance: f64,
    pub held: f64,
    pub available: f64,
    pub used: f64,
    pub allowance: f64,
}
pub async fn balance(db: &PgPool, company: &str) -> R<Balance> {
    let period = Utc::now().format("%Y-%m").to_string();
    let start = format!("{period}-01");
    let live = std::env::var("APP_MODE").is_ok_and(|v| v == "live");
    let mut tx = db.begin().await?;
    sqlx::query("insert into wallets (company_id, balance_credits) values ($1::uuid, $2) on conflict do nothing")
        .bind(company)
        .bind(if live { 0. } else { 5000. })
        .execute(&mut *tx)
        .await?;
    let w = sqlx::query("select balance_credits::float8 as b, monthly_grant::float8 as g, granted_period from wallets where company_id = $1::uuid for update")
        .bind(company)
        .fetch_one(&mut *tx)
        .await?;
    let mut bal: f64 = w.get("b");
    let grant: f64 = w.get("g");
    if grant > 0. && w.get::<Option<String>, _>("granted_period").as_deref() != Some(&period) {
        sqlx::query("update wallets set balance_credits = balance_credits + monthly_grant, granted_period = $2, updated_at = now() where company_id = $1::uuid")
            .bind(company).bind(&period).execute(&mut *tx).await?;
        sqlx::query("insert into credit_grants (company_id, credits, reason, by) values ($1::uuid, $2, 'Monthly grant', 'system')")
            .bind(company).bind(grant).execute(&mut *tx).await?;
        bal += grant;
    }
    tx.commit().await?;
    let held: f64 = sqlx::query_scalar("select coalesce(sum(credits),0)::float8 from ledger where company_id = $1::uuid and status = 'reserved'")
        .bind(company).fetch_one(db).await?;
    let used: f64 = sqlx::query_scalar("select coalesce(sum(credits),0)::float8 from ledger where company_id = $1::uuid and status = 'settled' and at >= $2::date")
        .bind(company).bind(&start).fetch_one(db).await?;
    let granted: f64 = sqlx::query_scalar("select coalesce(sum(credits),0)::float8 from credit_grants where company_id = $1::uuid and at >= $2::date")
        .bind(company).bind(&start).fetch_one(db).await?;
    Ok(Balance {
        balance: bal,
        held,
        available: (bal - held).max(0.),
        used,
        allowance: granted.max(bal + used).max(1.),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::DateTime;
    #[test]
    fn new_york_months() {
        let at = DateTime::parse_from_rfc3339("2026-12-01T03:00:00Z")
            .expect("time")
            .with_timezone(&Utc);
        // 3am UTC on Dec 1 is still November in New York.
        assert_eq!(ny_period(at), "2026-11");
        assert_eq!(ny_month_start(at).to_rfc3339(), "2026-11-01T04:00:00+00:00");
        assert_eq!(resets_on(at), "Dec 1");
        assert_eq!(month_name(at), "November");
        let dec = DateTime::parse_from_rfc3339("2026-12-21T12:00:00Z")
            .expect("time")
            .with_timezone(&Utc);
        assert_eq!(resets_on(dec), "Jan 1");
        assert_eq!(
            ny_month_start(dec).to_rfc3339(),
            "2026-12-01T05:00:00+00:00"
        );
        assert_eq!(money(50.), "$50");
        assert_eq!(money(12.5), "$12.50");
    }
}
