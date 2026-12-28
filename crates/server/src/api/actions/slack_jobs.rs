//! Slack chat jobs (the app's `pipeline/b/slack-jobs.ts`). slack.reply: a DM or @mention → the agent's answer in the
//! thread, under its name, or an action it proposes with Allow / Deny. slack.decide: a click on Allow or Deny, as the
//! person who clicked (their role must allow it, as for a click in the app). slack.need / slack.needDone: a Work item
//! posted to the person's DM (else the post channel) and struck through when it's handled. slack.workDecide: a Work
//! item's button clicked in Slack, the same as in Work.
use super::delegate::{self, Routed, routed_need};
use super::runner::{Done, JobCtx};
use super::{Cx, g, sv};
use crate::slack::{self as S, Who, agent_name, app_link};
use axum::http::{HeaderMap, HeaderValue, header};
use gtm_areas::b::ai::{self, Ask};
use gtm_areas::b::{CompanySession, Role};
use gtm_areas::toolkit::js;
use gtm_auth::own::SessionUser;
use gtm_db::effects::{self, Act, Key, Who as By};
use serde_json::{Value, json};
use sqlx::Row;

type E = String;
fn done(note: impl Into<String>) -> Done {
    Done {
        note: note.into(),
        cost_usd: 0.0,
        provider: None,
        progress: json!({}),
    }
}
fn by_agent(note: String) -> Done {
    Done {
        provider: Some("Agent".into()),
        ..done(note)
    }
}
fn role_word(r: Role) -> &'static str {
    match r {
        Role::Owner => "owner",
        Role::Editor => "editor",
        Role::Viewer => "viewer",
    }
}
/// The new look's role; people only in the older members table map across (admin → owner, member → editor).
async fn role_of(db: &gtm_db::PgPool, who: &Who, co: &str) -> Option<Role> {
    if let Some(u) = &who.user_id
        && let Ok(Some(r)) = gtm_auth::own::role_on(db, u, co).await
    {
        return Some(r);
    }
    match who.role.as_str() {
        "owner" | "admin" => Some(Role::Owner),
        "editor" | "member" => Some(Role::Editor),
        "viewer" => Some(Role::Viewer),
        _ => None,
    }
}
/// Where to answer: the DM itself, or the thread of the message.
fn place(m: &Value) -> Value {
    let mut w = json!({ "channel": m["channel"] });
    if !(m["im"] == true && m["thread"].is_null()) {
        w["thread_ts"] = if m["thread"].is_string() {
            m["thread"].clone()
        } else {
            m["ts"].clone()
        };
    }
    w
}
fn with(mut w: Value, extra: Value) -> Value {
    if let (Some(a), Value::Object(b)) = (w.as_object_mut(), extra) {
        a.extend(b);
    }
    w
}
/// The person, as an app session, to run an action as them.
fn session(who: &Who, co: &str, role: Role) -> CompanySession {
    CompanySession {
        user: SessionUser {
            id: who.user_id.clone().unwrap_or_default(),
            email: who.email.clone(),
            name: who.name.clone(),
        },
        company_id: co.to_owned(),
        role,
        session_id: None,
    }
}
fn local_headers() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(header::HOST, HeaderValue::from_static("local"));
    h
}
fn first_name(who: &Who) -> String {
    let f = who.name.split(' ').next().unwrap_or("");
    if f.is_empty() {
        who.email.clone()
    } else {
        f.to_owned()
    }
}

pub fn runs(kind: &str) -> bool {
    kind.starts_with("slack.")
}
pub async fn run(ctx: &JobCtx<'_>, kind: &str) -> Result<Done, E> {
    match kind {
        "slack.reply" => reply(ctx).await,
        "slack.decide" => decide(ctx).await,
        "slack.need" => need(ctx).await,
        "slack.needDone" => need_done(ctx).await,
        "slack.workDecide" => work_decide(ctx).await,
        _ => Err(format!("No job called {kind}")),
    }
}

/// One Slack post, once per `target` and `rev`: claimed before it leaves, its answer kept. Err: Slack said
/// no. None: it's going out in another run, or Slack's answer was lost (Work asks a person to look).
async fn say_once(
    ctx: &JobCtx<'_>,
    token: &str,
    key: (&str, &str, &str),
    what: &str,
    body: Value,
) -> Result<Option<Value>, E> {
    let (kind, target, rev) = key;
    let act = effects::act(
        &ctx.api.db,
        &Key::new(&ctx.company, kind, target, rev),
        &By::rule("slack.connected"),
        what,
        &body,
        |_| async {
            let v = S::say(token, body.clone()).await.map_err(S::fail_of)?;
            let id = v["ts"].as_str().map(str::to_owned);
            Ok((id, json!({ "ts": v["ts"], "channel": v["channel"] })))
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    match &act {
        Act::Refused(w) => Err(w.clone()),
        a => Ok(a.out().map(|(_, v)| v.clone())),
    }
}
/// The one answer to one Slack message.
async fn answer(ctx: &JobCtx<'_>, token: &str, body: Value) -> Result<Value, E> {
    let m = &ctx.input;
    let to = format!(
        "{}:{}:{}",
        sv(&m["channel"]),
        sv(&m["ts"]),
        Key::content_revision(&m["text"])
    );
    let what = format!(
        "Answer in Slack: {}",
        js::slice(body["text"].as_str().unwrap_or(""), 80)
    );
    let said = say_once(ctx, token, ("slack.reply", &to, "answer"), &what, body).await?;
    Ok(said.unwrap_or(Value::Null))
}

async fn reply(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let co = &ctx.company;
    let m = &ctx.input;
    let Some(token) = S::token_for(db, co).await else {
        return Ok(done("Slack isn't connected"));
    };
    let (team, user, text) = (sv(&m["team"]), sv(&m["user"]), sv(&m["text"]));
    if m["im"] == true
        && let Some(l) = S::try_link(db, co, &team, &user, &text).await
    {
        let said = match l {
            Some(email) => format!("Linked to {email}. Ask me anything, or name an agent first: “Search: what fell this week?”"),
            None => "That code didn't work or is over 10 minutes old. Make a new one in GTM Engineers: Settings › Connections › Slack.".into(),
        };
        answer(ctx, &token, with(place(m), json!({ "text": said }))).await?;
        return Ok(done("Slack link"));
    }
    let who = S::member_for(db, co, &team, &user, &token).await;
    let Some(who) = who.filter(|w| w.user_id.is_some()) else {
        answer(ctx, &token, with(place(m), json!({ "text": format!("I don't know you yet. In GTM Engineers, open Settings › Connections › Slack and press Link my Slack, then send me the code. ({})", app_link("/agent?open=flows:connections")) }))).await?;
        return Ok(done("Slack: someone not linked asked"));
    };
    let mut channel_agent: Option<String> = None;
    if m["im"] != true {
        let channel = sv(&m["channel"]);
        let fresh: Option<String> = sqlx::query_scalar("insert into slack_channels (team_id, channel_id, company_id) values ($1, $2, $3::uuid) on conflict do nothing returning channel_id")
            .bind(&team).bind(&channel).bind(co).fetch_optional(db).await.map_err(|e| e.to_string())?;
        if fresh.is_some()
            && let Ok(c) =
                S::call(&token, "conversations.info", &json!({ "channel": channel })).await
            && let Some(name) = c["channel"]["name"].as_str()
        {
            let _ = sqlx::query(
                "update slack_channels set name = $3 where team_id = $1 and channel_id = $2",
            )
            .bind(&team)
            .bind(&channel)
            .bind(name)
            .execute(db)
            .await;
        }
        channel_agent = sqlx::query_scalar(
            "select agent from slack_channels where team_id = $1 and channel_id = $2",
        )
        .bind(&team)
        .bind(&channel)
        .fetch_optional(db)
        .await
        .map_err(|e| e.to_string())?;
    }
    let (agent, ask) = S::pick_agent(&text, channel_agent.as_deref());
    let name = agent_name(&agent).unwrap_or("Chief of staff");
    if ask.is_empty() {
        answer(ctx, &token, with(place(m), json!({ "username": name, "text": format!("Hi {}. Ask me anything, or name an agent first: “Search: what fell this week?”", who.name.split(' ').next().unwrap_or("")) }))).await?;
        return Ok(done("Slack hello"));
    }
    if role_of(db, &who, co).await.is_none() {
        answer(
            ctx,
            &token,
            with(
                place(m),
                json!({ "text": "You're not on this company any more · ask an admin." }),
            ),
        )
        .await?;
        return Ok(done("Slack: not a member"));
    }
    // An explicit command ("/check the competitors") that maps to one of the agent's actions waits for Allow / Deny
    // (the in-app approval card, in Slack). Every other message goes to the AI whole.
    let routed = match ask.strip_prefix('/') {
        Some(_) => delegate::command(db, co, &agent, &ask)
            .await
            .map_err(|e| e.to_string())?,
        None => None,
    };
    match routed {
        Some(Routed::Answer(t)) => {
            answer(
                ctx,
                &token,
                with(place(m), json!({ "username": name, "text": t })),
            )
            .await?;
            return Ok(by_agent(format!("{name} answered in Slack")));
        }
        Some(Routed::Action { action, body, did }) => {
            if let Some(need) = super::need(&action).and(routed_need(&action)) {
                let mut b = [0u8; 2];
                getrandom::fill(&mut b).expect("the system random number source failed");
                let id = format!(
                    "sask_{}{}",
                    super::setup::base36(chrono::Utc::now().timestamp_millis() as u64),
                    b.iter().map(|x| format!("{x:02x}")).collect::<String>()
                );
                let need = role_word(need);
                sqlx::query("insert into slack_asks (id, company_id, team_id, channel, agent, did, action, need) values ($1, $2::uuid, $3, $4, $5, $6, $7::jsonb, $8)")
                    .bind(&id).bind(co).bind(&team).bind(sv(&m["channel"])).bind(&agent).bind(&did)
                    .bind(json!({ "name": action, "body": body }).to_string()).bind(need)
                    .execute(db).await.map_err(|e| e.to_string())?;
                let posted = answer(ctx, &token, with(place(m), json!({ "username": name, "text": format!("I can do that: {did}."), "blocks": S::ask_blocks(&id, &did, need) }))).await?;
                let _ = sqlx::query("update slack_asks set ts = $2 where id = $1")
                    .bind(&id)
                    .bind(posted["ts"].as_str().unwrap_or(""))
                    .execute(db)
                    .await;
                return Ok(by_agent(format!("{name} proposed an action in Slack")));
            }
        }
        None => {}
    }
    // A direct message is read by one person; a channel by everyone in it.
    let reader = who
        .user_id
        .as_deref()
        .filter(|_| m["im"] == true)
        .unwrap_or("");
    let a = ai::ask(
        db,
        co,
        who.user_id.as_deref(),
        Ask {
            system: Some(&format!(
                "You are the {name} agent of a B2B marketing team, answering in Slack. Answer in two short sentences, plain words.\n{}\n{}",
                gtm_areas::b::write_in::chat_line_for(db, co).await,
                gtm_areas::b::coworker::chat_cards(db, co, &agent, reader).await
            )),
            prompt: &ask,
            effort: Some("medium"),
            max_tokens: Some(600),
            fixture: Some(("chat_answer", vec![("agent", name.to_owned())])),
            ..Default::default()
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    answer(
        ctx,
        &token,
        with(place(m), json!({ "username": name, "text": a.text })),
    )
    .await?;
    Ok(by_agent(format!("{name} answered in Slack")))
}

async fn decide(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let co = &ctx.company;
    let i = &ctx.input;
    let (ask_id, team, user, choice) = (
        sv(&i["askId"]),
        sv(&i["team"]),
        sv(&i["user"]),
        sv(&i["choice"]),
    );
    let Some(token) = S::token_for(db, co).await else {
        return Ok(done("Slack isn't connected"));
    };
    let Some(ask) = sqlx::query("select channel, ts, did, action, need, state, decided_by from slack_asks where id = $1 and company_id = $2::uuid")
        .bind(&ask_id).bind(co).fetch_optional(db).await.map_err(|e| e.to_string())?
    else {
        return Ok(done("Slack: no such ask"));
    };
    let channel: String = ask.get("channel");
    let ts: String = ask.get("ts");
    let did: String = ask.get("did");
    let tell = |text: String| {
        let (token, channel, user) = (token.clone(), channel.clone(), user.clone());
        async move {
            let _ = S::whisper(
                &token,
                json!({ "channel": channel, "user": user, "text": text }),
            )
            .await;
        }
    };
    let state: String = ask.get("state");
    if state != "asked" {
        tell(format!(
            "Already {state} by {}.",
            ask.get::<Option<String>, _>("decided_by")
                .unwrap_or_default()
        ))
        .await;
        return Ok(done("Slack: already decided"));
    }
    let who = S::member_for(db, co, &team, &user, &token).await;
    let role = match &who {
        Some(w) if w.user_id.is_some() => role_of(db, w, co).await,
        _ => None,
    };
    let (Some(who), Some(role)) = (who, role) else {
        tell("Link your Slack in GTM Engineers first (Settings › Connections › Slack).".into())
            .await;
        return Ok(done("Slack: not linked"));
    };
    let by = first_name(&who);
    let finish = |st: &'static str, line: String| {
        let (token, channel, ts, by, id) = (
            token.clone(),
            channel.clone(),
            ts.clone(),
            by.clone(),
            ask_id.clone(),
        );
        async move {
            let _ = sqlx::query("update slack_asks set state = $2, decided_by = $3, decided_at = now() where id = $1")
                .bind(&id).bind(st).bind(&by).execute(db).await;
            if !ts.is_empty() {
                let _ = S::update(&token, json!({ "channel": channel, "ts": ts, "text": line, "blocks": [{ "type": "section", "text": { "type": "mrkdwn", "text": line } }] })).await;
            }
        }
    };
    // One decision, once: whoever gets the row decides, and a second click (or this job run again) finds it decided.
    let take = |st: &'static str| {
        let (by, id) = (by.clone(), ask_id.clone());
        async move {
            sqlx::query("update slack_asks set state = $2, decided_by = $3, decided_at = now() where id = $1 and state = 'asked'")
                .bind(&id).bind(st).bind(&by).execute(db).await.map(|r| r.rows_affected() == 1).map_err(|e| e.to_string())
        }
    };
    let late = || async {
        let now: Option<(String, Option<String>)> =
            sqlx::query_as("select state, decided_by from slack_asks where id = $1")
                .bind(&ask_id)
                .fetch_optional(db)
                .await
                .ok()
                .flatten();
        let (st, who) = now.unwrap_or_default();
        tell(format!("Already {st} by {}.", who.unwrap_or_default())).await;
        done("Slack: already decided")
    };
    if choice == "deny" {
        if !take("denied").await? {
            return Ok(late().await);
        }
        finish("denied", format!("~{did}~ · denied by {by}")).await;
        return Ok(done(format!("Denied in Slack: {did}")));
    }
    let need: String = ask.get("need");
    let need_role = Role::parse(&need).unwrap_or(Role::Editor);
    if role < need_role {
        tell(
            if need == "owner" {
                "Only an owner can allow this."
            } else {
                "You can look but not allow this."
            }
            .into(),
        )
        .await;
        return Ok(done("Slack: role too low"));
    }
    let action: Value = ask.get("action");
    let s = session(&who, co, role);
    let h = local_headers();
    let cx = Cx {
        api: ctx.api,
        s: &s,
        h: &h,
    };
    let name = sv(g(&action, "name"));
    if !take("allowed").await? {
        return Ok(late().await);
    }
    match super::run(&cx, &name, g(&action, "body")).await {
        Ok(_) => {
            finish(
                "allowed",
                format!(
                    "✓ *{did}* · allowed by {by}. It's in Work: {}",
                    app_link("/agent")
                ),
            )
            .await;
        }
        Err(e) => {
            let why = match e {
                super::AErr::Bad(m) | super::AErr::Other(m) => m,
                super::AErr::Session(s) => s.message,
            };
            finish(
                "failed",
                format!(
                    "*{did}* · allowed by {by}, but it didn't start: {}",
                    js::slice(&why, 200)
                ),
            )
            .await;
        }
    }
    Ok(done(format!("Allowed in Slack: {did}")))
}

/// Where a Work item goes: the person it names, in a DM, when their Slack is linked; else the post channel (`false`:
/// not a DM).
async fn target_for(
    db: &gtm_db::PgPool,
    co: &str,
    who: Option<&str>,
) -> Option<(String, String, bool)> {
    let i = sqlx::query("select team_id, post_channel from slack_installs where company_id = $1::uuid and removed_at is null")
        .bind(co).fetch_optional(db).await.ok().flatten()?;
    let team: String = i.get("team_id");
    if let Some(w) = who {
        let w = w.to_lowercase().trim().to_owned();
        let p = gtm_areas::b::budgets::people_of(db, co)
            .await
            .into_iter()
            .find(|(e, n, _)| {
                let n = n.to_lowercase();
                *e == w || n == w || n.split(' ').next() == Some(w.as_str())
            });
        if let Some((email, _, _)) = p {
            let s: Option<String> = sqlx::query_scalar(
                "select slack_user from slack_people where team_id = $1 and email = $2",
            )
            .bind(&team)
            .bind(&email)
            .fetch_optional(db)
            .await
            .ok()
            .flatten();
            if let Some(s) = s {
                return Some((team, s, true));
            }
        }
    }
    i.get::<Option<String>, _>("post_channel")
        .map(|c| (team, c, false))
}

pub fn need_blocks(c: &Value) -> Value {
    let title = sv(&c["title"]);
    let head = match c["sub"].as_str() {
        Some(s) => format!("*{title}*\n{s}"),
        None => format!("*{title}*"),
    };
    let mut buttons: Vec<Value> = vec![];
    // Only buttons that do something on the server; anything else opens the app.
    if js::truthy(&c["action"]) && js::truthy(&c["primary_action"]) {
        buttons.push(json!({ "type": "button", "action_id": "work_primary", "style": "primary", "text": { "type": "plain_text", "text": js::slice(&sv(&c["primary_action"]["label"]), 70) }, "value": c["id"] }));
    }
    if js::truthy(&c["alt_action"]) && js::truthy(&c["secondary_action"]) {
        buttons.push(json!({ "type": "button", "action_id": "work_secondary", "text": { "type": "plain_text", "text": js::slice(&sv(&c["secondary_action"]["label"]), 70) }, "value": c["id"] }));
    }
    buttons.push(json!({ "type": "button", "action_id": "open", "text": { "type": "plain_text", "text": "Open in app" }, "url": app_link("/agent?open=work") }));
    json!([{ "type": "section", "text": { "type": "mrkdwn", "text": js::slice(&head, 2900) } }, { "type": "actions", "elements": buttons }])
}
async fn card(db: &gtm_db::PgPool, co: &str, id: &str) -> Result<Option<Value>, E> {
    sqlx::query_scalar("select to_jsonb(x) from (select id, agent, title, sub, who, grp, primary_action, secondary_action, action, alt_action from needs_attention where company_id = $1::uuid and id = $2) x")
        .bind(co).bind(id).fetch_optional(db).await.map_err(|e| e.to_string())
}

async fn need(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let co = &ctx.company;
    let need_id = sv(&ctx.input["needId"]);
    let c = card(db, co, &need_id).await?;
    let Some(c) = c.filter(|c| c["grp"] == "needs") else {
        return Ok(done("Slack: nothing to post"));
    };
    let who = c["who"].as_str().filter(|w| !w.trim().is_empty());
    let to = target_for(db, co, who).await;
    let token = S::token_for(db, co).await;
    let (Some((team, channel, dm)), Some(token)) = (to, token) else {
        return Ok(done("Slack: no channel or person to post to"));
    };
    let title = sv(&c["title"]);
    let username = agent_name(&sv(&c["agent"])).unwrap_or("Chief of staff");
    // A card for one person whose Slack isn't linked: the channel hears only that something waits for them, never
    // the card's words (a DM's fallback doesn't widen who reads it).
    let body = match who.filter(|_| !dm) {
        Some(who) => {
            let line = format!("Something is waiting for {who} in GTM Engineers.");
            json!({ "channel": channel, "username": username, "text": line, "blocks": [
                { "type": "section", "text": { "type": "mrkdwn", "text": line } },
                { "type": "actions", "elements": [{ "type": "button", "action_id": "open", "text": { "type": "plain_text", "text": "Open in app" }, "url": app_link("/agent?open=work") }] }] })
        }
        None => {
            json!({ "channel": channel, "username": username, "text": title, "blocks": need_blocks(&c) })
        }
    };
    // This job is one notification: run again after an interruption, it is the same one.
    let posted = say_once(
        ctx,
        &token,
        ("slack.need", &need_id, &ctx.id),
        &format!("Slack message: {title}"),
        body,
    )
    .await?;
    let Some(posted) = posted else {
        return Ok(done(format!("No clear answer from Slack: {title}")));
    };
    // A DM's channel id comes back in the answer; the message is updated there later.
    sqlx::query("insert into slack_need_posts (company_id, need_id, team_id, channel, ts) values ($1::uuid, $2, $3, $4, $5)
        on conflict (company_id, need_id) do update set channel = $4, ts = $5, posted_at = now()")
        .bind(co).bind(&need_id).bind(&team).bind(posted["channel"].as_str().unwrap_or(&channel)).bind(posted["ts"].as_str().unwrap_or(""))
        .execute(db).await.map_err(|e| e.to_string())?;
    Ok(done(format!("Posted to Slack: {title}")))
}

async fn need_done(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let co = &ctx.company;
    let need_id = sv(&ctx.input["needId"]);
    let p = sqlx::query(
        "select channel, ts from slack_need_posts where company_id = $1::uuid and need_id = $2",
    )
    .bind(co)
    .bind(&need_id)
    .fetch_optional(db)
    .await
    .map_err(|e| e.to_string())?;
    let c = card(db, co, &need_id).await?;
    let token = S::token_for(db, co).await;
    let (Some(p), Some(c), Some(token)) = (p, c, token) else {
        return Ok(done("Slack: nothing to update"));
    };
    let ts: String = p.get("ts");
    if ts.is_empty() {
        return Ok(done("Slack: nothing to update"));
    }
    let title = sv(&c["title"]);
    let channel: String = p.get("channel");
    // Posted to the channel for someone without a DM: the update stays as general as the post was.
    let generic =
        c["who"].as_str().is_some_and(|w| !w.trim().is_empty()) && !channel.starts_with('D');
    let line = if generic {
        "✓ Done".to_owned()
    } else {
        format!("✓ ~{title}~ · {}", c["sub"].as_str().unwrap_or("done"))
    };
    S::update(&token, json!({ "channel": channel, "ts": ts, "text": line, "blocks": [{ "type": "section", "text": { "type": "mrkdwn", "text": js::slice(&line, 2900) } }] })).await?;
    Ok(done(format!("Updated in Slack: {title}")))
}

async fn work_decide(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let co = &ctx.company;
    let i = &ctx.input;
    let (need_id, team, user, choice, channel) = (
        sv(&i["needId"]),
        sv(&i["team"]),
        sv(&i["user"]),
        sv(&i["choice"]),
        sv(&i["channel"]),
    );
    let Some(token) = S::token_for(db, co).await else {
        return Ok(done("Slack isn't connected"));
    };
    let tell = |text: String| {
        let (token, channel, user) = (token.clone(), channel.clone(), user.clone());
        async move {
            let _ = S::whisper(
                &token,
                json!({ "channel": channel, "user": user, "text": text }),
            )
            .await;
        }
    };
    let who = S::member_for(db, co, &team, &user, &token).await;
    let role = match &who {
        Some(w) if w.user_id.is_some() => role_of(db, w, co).await,
        _ => None,
    };
    let (Some(who), Some(role)) = (who, role) else {
        tell("Link your Slack in GTM Engineers first (Settings › Connections › Slack).".into())
            .await;
        return Ok(done("Slack: not linked"));
    };
    if role < Role::Editor {
        tell("You can look but not decide this.".into()).await;
        return Ok(done("Slack: role too low"));
    }
    let s = session(&who, co, role);
    let h = local_headers();
    let cx = Cx {
        api: ctx.api,
        s: &s,
        h: &h,
    };
    match super::work::decide_work(&cx, &json!({ "id": need_id, "choice": choice })).await {
        Ok(r) if r["said"] == "Already done" => tell("Already done.".into()).await,
        // It has something to look at first: nothing was decided.
        Ok(r) if r["open"].is_string() => tell("Open it in GTM Engineers to do that.".into()).await,
        Ok(_) => {}
        Err(e) => {
            let m = match e {
                super::AErr::Bad(m) | super::AErr::Other(m) => m,
                super::AErr::Session(s) => s.message,
            };
            tell(js::slice(&m, 200)).await;
        }
    }
    Ok(done(format!("Decided in Slack: {need_id}")))
}
