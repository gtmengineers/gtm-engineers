//! Chief of staff's and team chats' actions (the app's `pipeline/actions/chief.ts`). Chats are saved (team_chats,
//! chat_messages, chat_reads); every write signals frame.teamChats on the live channel. A person's message is always
//! written as the signed-in person, whatever the client says.
use super::{AErr, AR, Cx, bad, g, sv};
use gtm_areas::b::chief::{AGENT_KEYS, company_people};
use gtm_areas::b::jobs::{Opts, enqueue_in};
use gtm_areas::toolkit::js;
use regex::Regex;
use serde_json::{Map, Value, json};
use sqlx::Row;
use std::sync::LazyLock;

const NAMES: &[(&str, &[&str])] = &[
    ("chief", &["Chief", "Chief of staff"]),
    ("search", &["Search", "Search & AI answers"]),
    ("abm", &["ABM"]),
    ("outbound", &["Outbound"]),
    ("linkedin", &["LinkedIn"]),
    ("newsletter", &["Newsletter"]),
    ("creatives", &["Creatives"]),
    ("pr", &["PR", "PR & Media"]),
    ("ads", &["Ads"]),
];
fn now_label() -> String {
    gtm_areas::b::schedules::fmt_when(chrono::Utc::now())
}
/// A person's first name as chats show it (their email's first part when they have no name yet).
fn first_of(cx: &Cx<'_>) -> String {
    let n = if cx.s.user.name.is_empty() {
        cx.s.user.email.split('@').next().unwrap_or("").to_owned()
    } else {
        cx.s.user.name.clone()
    };
    n.split(char::is_whitespace).next().unwrap_or("").to_owned()
}

struct Chat {
    id: String,
    agents: Vec<String>,
}
async fn chat(cx: &Cx<'_>, id: &str) -> Result<Chat, AErr> {
    let r =
        sqlx::query("select id, agents from team_chats where company_id = $1::uuid and id = $2")
            .bind(cx.co())
            .bind(id)
            .fetch_optional(cx.db())
            .await?
            .ok_or_else(|| bad("That chat is gone"))?;
    Ok(Chat {
        id: r.get("id"),
        agents: r.get("agents"),
    })
}
async fn chat_exists(cx: &Cx<'_>, id: &str) -> Result<bool, AErr> {
    let r: Option<i32> =
        sqlx::query_scalar("select 1 from team_chats where company_id = $1::uuid and id = $2")
            .bind(cx.co())
            .bind(id)
            .fetch_optional(cx.db())
            .await?;
    Ok(r.is_some())
}

/// Who a message names with @: people by first name, agents by name.
async fn mentions_of(cx: &Cx<'_>, text: &str) -> Result<Vec<String>, AErr> {
    let low = text.to_lowercase();
    let people = company_people(cx.db(), cx.co()).await?;
    let mut out: Vec<String> = people
        .iter()
        .filter(|p| low.contains(&format!("@{}", js::string(&p["first"]).to_lowercase())))
        .map(|p| js::string(&p["id"]))
        .collect();
    for k in AGENT_KEYS {
        let names = NAMES
            .iter()
            .find(|(x, _)| *x == k)
            .map_or(&[][..], |(_, n)| *n);
        if names
            .iter()
            .any(|n| low.contains(&format!("@{}", n.to_lowercase())))
        {
            out.push(k.to_owned());
        }
    }
    Ok(out)
}

/// A live signal to the company's open tabs (the live channel's "signal" event). Nothing is stored.
async fn signal(cx: &Cx<'_>, sig: Value) -> Result<(), sqlx::Error> {
    let mut m = Map::new();
    m.insert("company".into(), json!(cx.co()));
    m.insert("version".into(), json!(0));
    m.insert("signal".into(), sig);
    sqlx::query("select pg_notify('gtm_changed', $1)")
        .bind(gtm_areas::wh::store::stringify(&Value::Object(m)))
        .execute(cx.db())
        .await?;
    Ok(())
}

async fn mark_read(cx: &Cx<'_>, chat_id: &str) -> Result<(), sqlx::Error> {
    sqlx::query("insert into chat_reads (company_id, chat_id, user_id, read_at) values ($1::uuid, $2, $3::uuid, now()) on conflict (company_id, chat_id, user_id) do update set read_at = now()")
        .bind(cx.co())
        .bind(chat_id)
        .bind(&cx.s.user.id)
        .execute(cx.db())
        .await?;
    Ok(())
}

/// The client key of an @agent's answer to one placeholder: one answer job per placeholder, however often it's asked.
fn answer_key(chat_id: &str, msg_id: &str) -> String {
    format!("team:{chat_id}:{msg_id}")
}

/// Queue the @agent's answer for one Thinking placeholder (`chief.chatAnswer`, keyed by the placeholder, so a post
/// sent again, a retry or an old screen's `askInChat` gets the same job).
async fn queue_answer(
    c: &mut sqlx::PgConnection,
    cx: &Cx<'_>,
    chat_id: &str,
    msg_id: &str,
    agent: &str,
    ask: &str,
) -> Result<(), AErr> {
    let input = json!({ "chatId": chat_id, "msgId": msg_id, "agent": agent, "ask": ask, "userId": cx.s.user.id, "clientKey": answer_key(chat_id, msg_id) });
    enqueue_in(
        c,
        cx.co(),
        "chief.chatAnswer",
        &input,
        Opts {
            why: Some("asked"),
            user_id: cx.user_id(),
            many: true,
            ..Default::default()
        },
    )
    .await?;
    Ok(())
}

/// A post: the person's message, and a Thinking placeholder for each @agent with that agent's answer queued, all in
/// one transaction (the answers were queued by a second request from the screen, so a lost
/// response or a reload left a placeholder Thinking for good). A placeholder for an agent that isn't in the chat is
/// left out.
async fn insert_msgs(
    cx: &Cx<'_>,
    chat_id: &str,
    msgs: &[Value],
    thread: Option<String>,
) -> Result<(), AErr> {
    let c = chat(cx, chat_id).await?;
    let msgs = &msgs[..msgs.len().min(20)];
    // What the person said in this post: what each @agent answers.
    let said = msgs
        .iter()
        .find(|m| !js::truthy(g(m, "thinking")) && g(m, "text").is_string())
        .map(|m| sv(g(m, "text")))
        .unwrap_or_default();
    // Who each message names, read before the transaction opens: a second connection while holding one hangs the post
    // when the pool is busy (an open tab, a few posts at once).
    let mut named: Vec<Vec<String>> = Vec::with_capacity(msgs.len());
    for m in msgs {
        named.push(match g(m, "text").as_str() {
            Some(t) => mentions_of(cx, t).await?,
            None => Vec::new(),
        });
    }
    let mut tx = cx.db().begin().await?;
    for (m, mentions) in msgs.iter().zip(named) {
        if !m.is_object() {
            return Err(AErr::Other(
                "Cannot read properties of a message that isn't one".into(),
            ));
        }
        let from = g(m, "from");
        let is_agent = from
            .as_str()
            .is_some_and(|f| c.agents.iter().any(|a| a == f) || AGENT_KEYS.contains(&f));
        let thinking = js::truthy(g(m, "thinking"));
        if is_agent && !thinking {
            return Err(bad("You can't post as an agent"));
        }
        // Only an agent in the chat answers in it (as askInChat checks).
        let answers = is_agent
            && thinking
            && from
                .as_str()
                .is_some_and(|f| c.agents.iter().any(|a| a == f) || f == "chief");
        if is_agent && thinking && !answers {
            continue;
        }
        let author = if is_agent {
            sv(from)
        } else {
            cx.s.user.id.clone()
        };
        let text = g(m, "text").as_str().map(str::to_owned);
        if let Some(why) = text.as_deref().and_then(gtm_areas::b::chat_store::too_long) {
            return Err(bad(why));
        }
        let at = g(m, "at");
        let at = if js::truthy(at) {
            js::string(at)
        } else {
            now_label()
        };
        let id = js::slice(&js::tpl(g(m, "id")), 80);
        sqlx::query("insert into chat_messages (company_id, chat_id, id, thread_id, author, text, thinking, mentions, at) values ($1::uuid, $2, $3, $4, $5, $6, $7, $8, $9) on conflict (company_id, chat_id, id) do nothing")
            .bind(cx.co())
            .bind(chat_id)
            .bind(&id)
            .bind(&thread)
            .bind(&author)
            .bind(&text)
            .bind(thinking)
            .bind(&mentions)
            .bind(at)
            .execute(&mut *tx)
            .await?;
        if answers && !said.trim().is_empty() {
            queue_answer(&mut tx, cx, chat_id, &id, &author, &said).await?;
        }
    }
    tx.commit().await?;
    // @mentioned people: a signal for their open tabs and Mac app; email when away.
    for m in msgs {
        if let Some(t) = g(m, "text").as_str()
            && !js::truthy(g(m, "thinking"))
        {
            notify_mentions(cx, chat_id, &js::slice(&js::tpl(g(m, "id")), 80), t).await?;
        }
    }
    // Writing in a chat reads it.
    mark_read(cx, chat_id).await?;
    Ok(())
}

/// Away = no request from them in the last 10 minutes. They get one email per message.
async fn notify_mentions(cx: &Cx<'_>, chat_id: &str, msg_id: &str, text: &str) -> Result<(), AErr> {
    static UUID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f-]{36}$").expect("re"));
    let ids: Vec<String> = mentions_of(cx, text)
        .await?
        .into_iter()
        .filter(|id| UUID.is_match(id) && *id != cx.s.user.id)
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    let name = first_of(cx);
    let chat_name: Option<String> =
        sqlx::query_scalar("select name from team_chats where company_id = $1::uuid and id = $2")
            .bind(cx.co())
            .bind(chat_id)
            .fetch_optional(cx.db())
            .await?;
    let chat_name = chat_name.unwrap_or_else(|| "a chat".into());
    for id in ids {
        signal(cx, json!({ "chat": chat_id, "user": cx.s.user.id, "name": name, "kind": "mention", "to": id, "text": js::slice(text, 200) })).await?;
        let away = sqlx::query("select u.email, coalesce((select max(last_seen) from sessions where user_id = u.id), 'epoch') < now() - interval '10 minutes' as away from users u where u.id = $1::uuid")
            .bind(&id)
            .fetch_optional(cx.db())
            .await?;
        let Some(away) = away.filter(|r| r.get::<bool, _>("away")) else {
            continue;
        };
        let marked: Option<i32> = sqlx::query_scalar("update chat_messages set notified = array_append(notified, $4) where company_id = $1::uuid and chat_id = $2 and id = $3 and not ($4 = any(notified)) returning 1")
            .bind(cx.co())
            .bind(chat_id)
            .bind(msg_id)
            .bind(&id)
            .fetch_optional(cx.db())
            .await?;
        if marked.is_none() {
            continue;
        }
        let origin = match std::env::var("APP_URL").ok().filter(|v| !v.is_empty()) {
            Some(u) if std::env::var("NODE_ENV").as_deref() == Ok("production") => u,
            _ => format!(
                "http://localhost:{}",
                std::env::var("PORT").unwrap_or_else(|_| "3411".into())
            ),
        };
        let email: String = away.get("email");
        let body = format!(
            "{name} in {chat_name}:\n\n“{}”\n\nOpen the chat: {origin}/agent/chat/{}",
            js::slice(text, 600),
            url::form_urlencoded::byte_serialize(chat_id.as_bytes())
                .collect::<String>()
                .replace('+', "%20")
        );
        if crate::mail::mode().live {
            let _ = crate::mail::send(
                &email,
                &format!("{name} mentioned you in {chat_name}"),
                &body,
            )
            .await;
        } else {
            println!("\n[mail off] To {email}: {name} mentioned you in {chat_name}\n");
        }
    }
    Ok(())
}

async fn own(cx: &Cx<'_>, chat_id: &str, msg_id: &str) -> Result<(), AErr> {
    let author: Option<String> = sqlx::query_scalar("select author from chat_messages where company_id = $1::uuid and chat_id = $2 and id = $3 and deleted_at is null")
        .bind(cx.co())
        .bind(chat_id)
        .bind(msg_id)
        .fetch_optional(cx.db())
        .await?;
    let Some(a) = author else {
        return Err(bad("That message is gone"));
    };
    if a != cx.s.user.id {
        return Err(bad("Only its author can change a message"));
    }
    Ok(())
}

/// A plan step's hand-off, inside the caller's transaction: the question in the agent's chat, its
/// job and the link between them commit together with the step's start, or not at all. The same key again gets the
/// first one's job. `extra` goes into the job's input (the step's attempt). As chief.ask: chief.delegate's role check,
/// the person's own chat only, one answer at a time in a chat.
pub(crate) async fn ask_in(
    tx: &mut sqlx::PgConnection,
    cx: &Cx<'_>,
    agent: &str,
    ask: &str,
    chat: &str,
    key: &str,
    extra: &Value,
) -> Result<String, AErr> {
    use gtm_areas::b::{chat_store as store, memory};
    let need = super::need("chief.delegate").unwrap_or(gtm_areas::b::Role::Editor);
    if cx.s.role < need {
        return Err(bad("You can look but not change things here"));
    }
    if !AGENT_KEYS.contains(&agent) {
        return Err(bad("No such agent"));
    }
    let ask = js::trim(ask).to_owned();
    if ask.is_empty() {
        return Err(bad("Say what you want"));
    }
    if let Some(why) = store::too_long(&ask) {
        return Err(bad(why));
    }
    let (co, user) = (cx.co(), cx.s.user.id.as_str());
    let chat_id = memory::chat_key(chat, user, agent);
    if !store::may_use_in(&mut *tx, co, &chat_id, user).await? {
        return Err(bad(memory::CHAT_GONE));
    }
    // The same hand-off again (a retried start): the job it queued.
    if let Some((_, Some(j))) = store::sent_in(&mut *tx, co, &chat_id, key).await? {
        return Ok(j);
    }
    let live: Option<String> = sqlx::query_scalar(&format!(
        "select id::text from jobs where company_id = $1::uuid and chat_id = $2 and kind = 'chief.ask' and {}",
        gtm_areas::b::jobs::LIVE
    ))
    .bind(co)
    .bind(&chat_id)
    .fetch_optional(&mut *tx)
    .await?;
    if live.is_some() {
        return Err(bad(gtm_areas::b::jobs::BUSY_CHAT));
    }
    // On this transaction's own connection: asking the pool for another while holding one can stall every start.
    let ask =
        memory::prepare_ask_in(&mut *tx, co, user, agent, &chat_id, &Value::Null, &ask).await?;
    memory::end_notes_in(&mut *tx, co).await?;
    let mem_gen = memory::generation_in(&mut *tx, co).await?;
    let mut input = json!({ "agent": agent, "ask": ask, "via": "server", "userId": user, "chatId": chat_id,
        "clientKey": key, "memGen": mem_gen, "stored": true });
    if let (Some(m), Some(x)) = (input.as_object_mut(), extra.as_object()) {
        for (k, v) in x {
            m.insert(k.clone(), v.clone());
        }
    }
    let a = store::append_in(&mut *tx, co, &chat_id, "user", &ask, None, Some(key), None).await?;
    if let (true, Some(j)) = (a.dup, &a.job) {
        return Ok(j.clone());
    }
    let (id, _) = enqueue_in(
        &mut *tx,
        co,
        "chief.ask",
        &input,
        Opts {
            user_id: Some(user),
            many: true,
            ..Default::default()
        },
    )
    .await?;
    store::attach_job_in(&mut *tx, co, &chat_id, a.seq, &id).await?;
    Ok(id)
}

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    match name {
        "frame.editChatMessage" => {
            let (chat_id, msg_id) = (sv(g(b, "chatId")), sv(g(b, "msgId")));
            let text = js::trim(&sv(g(b, "text"))).to_owned();
            if let Some(why) = gtm_areas::b::chat_store::too_long(&text) {
                return Err(bad(why));
            }
            if text.is_empty() {
                return Err(bad("Say something, or delete the message"));
            }
            own(cx, &chat_id, &msg_id).await?;
            let mentions = mentions_of(cx, &text).await?;
            sqlx::query("update chat_messages set text = $4, edited_at = now(), mentions = $5 where company_id = $1::uuid and chat_id = $2 and id = $3")
                .bind(cx.co()).bind(&chat_id).bind(&msg_id).bind(&text).bind(&mentions)
                .execute(cx.db()).await?;
            Ok(json!({ "ok": true }))
        }
        "frame.deleteChatMessage" => {
            let (chat_id, msg_id) = (sv(g(b, "chatId")), sv(g(b, "msgId")));
            own(cx, &chat_id, &msg_id).await?;
            sqlx::query("update chat_messages set text = null, event = null, mentions = '{}', deleted_at = now() where company_id = $1::uuid and chat_id = $2 and id = $3")
                .bind(cx.co()).bind(&chat_id).bind(&msg_id)
                .execute(cx.db()).await?;
            Ok(json!({ "ok": true }))
        }
        "frame.chatSignal" => {
            let Some(kind) = g(b, "kind")
                .as_str()
                .filter(|k| ["here", "leave", "typing", "stop"].contains(k))
            else {
                return Err(bad("Something went wrong. Refresh and try again."));
            };
            let chat_id = js::slice(&sv(g(b, "chatId")), 80);
            if !chat_exists(cx, &chat_id).await? {
                return Err(bad("That chat is gone"));
            }
            signal(cx, json!({ "chat": chat_id, "user": cx.s.user.id, "name": first_of(cx), "kind": kind })).await?;
            Ok(json!({ "ok": true }))
        }
        "chief.ask" => {
            let agent = g(b, "agent")
                .as_str()
                .filter(|a| AGENT_KEYS.contains(a))
                .unwrap_or("chief");
            // The whole message, as typed: one too long for a message is refused with a reason, never cut.
            let ask = js::trim(&sv(g(b, "ask"))).to_owned();
            if ask.is_empty() {
                return Err(bad("Say what you want"));
            }
            if let Some(why) = gtm_areas::b::chat_store::too_long(&ask) {
                return Err(bad(why));
            }
            if cx.s.user.id == "demo" {
                return Ok(json!({ "id": null }));
            }
            use gtm_areas::b::{chat_store as store, memory};
            // Every ask belongs to a chat; the chat keeps every message on the server, one row each.
            let chat_id = memory::chat_key(&sv(g(b, "chatId")), &cx.s.user.id, agent);
            // A chat is the person's own: another member's chat id (seen on a company-wide card) is refused before
            // anything of it is read, appended or resumed.
            if !store::may_use(cx.db(), cx.co(), &chat_id, &cx.s.user.id).await? {
                return Err(bad(memory::CHAT_GONE));
            }
            let history = g(b, "history");
            // The screen's one-time id for this send: the same send again (a double click, a retry, two windows) gets
            // the first one's answer instead of running twice.
            static KEY: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_:.-]{6,80}$").expect("re"));
            let key = g(b, "clientKey").as_str().filter(|k| KEY.is_match(k));
            let (co, user) = (cx.co(), cx.s.user.id.as_str());
            let answer = |id: &str| json!({ "id": id, "via": "server" });
            // "Remember …", "forget …", "what do you know about me?" go to the AI too; it keeps or drops notes with its remember / forget tools.
            // Every ask is answered on the server, so the agent can look things up and start work. On the Mac the company
            // AI there is the person's own Claude Code / Codex, through the app's AI bridge.
            static MODEL: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"^claude-(opus|sonnet|haiku)-[\d-]+$").expect("re"));
            let model = sv(g(b, "model"));
            let mut input = json!({ "agent": agent, "ask": ask, "via": "server", "userId": user, "chatId": chat_id });
            if MODEL.is_match(&model) {
                input["model"] = json!(model);
            }
            // Words the app kept and handed on (a trigger, a delegated ask): checked against what the person asked to
            // forget again when the answer runs.
            if g(b, "stored") == &json!(true) {
                input["stored"] = json!(true);
            }
            // One key for this send (chat_message.client_key and the job's): a double click or a second window
            // gets the first one's answer.
            if let Some(k) = key {
                input["clientKey"] = json!(k);
            }
            // The company's memory generation now (≤ the run's when it starts): a CLI session this run makes is old
            // once anything is forgotten after this (`chat_store::set_cli_session`).
            let mem_gen = memory::generation(cx.db(), co).await?;
            input["memGen"] = json!(mem_gen);
            // Continue after a Stop: it always knows the job it continues (`continueFrom`, the stopped one) and the
            // first one of the line (`continueOf`: the original task, its transcript and tool calls), so it can carry
            // on without a session. The stopped answer's CLI session carries on only when it was made at the current
            // memory generation: one made before a forget may still hold the forgotten fact.
            let from = sv(g(b, "continueFrom"));
            // The stopped answer this Continue replaces (checked to be this person's, in this chat).
            let mut replaces: Option<String> = None;
            if !from.is_empty() {
                let r = sqlx::query(
                    "select id::text as id, progress->'session' as session, input->>'continueOf' as root,
                            coalesce((input->>'memGen')::bigint, 0) as gen
                       from jobs where company_id = $1::uuid and id::text = $2 and kind = 'chief.ask' and created_by = $3::uuid
                        and coalesce(chat_id, input->>'chatId') = $4",
                )
                .bind(co)
                .bind(&from)
                .bind(user)
                .bind(&chat_id)
                .fetch_optional(cx.db())
                .await?;
                if let Some(r) = r {
                    let id: String = r.get("id");
                    let root = r
                        .get::<Option<String>, _>("root")
                        .filter(|x| !x.is_empty())
                        .unwrap_or_else(|| id.clone());
                    // A plan's stopped answer (its step's own, a delegated or scheduled hand-off's, an approved
                    // child's): the steps that own it are found in the work graph and claimed under their plans'
                    // locks in the transaction that queues the Continue.
                    replaces = Some(id.clone());
                    input["continueOf"] = json!(root);
                    input["continueFrom"] = json!(id);
                    input["continued"] = json!(true);
                    let made_at: i64 = r.get("gen");
                    if made_at >= mem_gen
                        && let Some(s) = r
                            .get::<Option<Value>, _>("session")
                            .filter(Value::is_object)
                    {
                        input["resume"] = s;
                    }
                } else {
                    // Not this person's stopped answer in this chat: never carried on here.
                    return Err(bad("That answer can't be continued in this chat"));
                }
            }
            let opts = || Opts {
                user_id: Some(user),
                many: true,
                ..Default::default()
            };
            // The same send again: its answer. One that broke off before its job was kept (an older version kept the
            // question and its job apart) gets its job now, under the question's lock, instead of no answer at all.
            if let Some(k) = key {
                let mut tx = cx.db().begin().await?;
                match store::sent_in(&mut tx, co, &chat_id, k).await? {
                    Some((_, Some(j))) => return Ok(answer(&j)),
                    Some((seq, None)) => {
                        let steps = match &replaces {
                            Some(old) => super::goal::claim_replacement_in(
                                &mut tx,
                                co,
                                old,
                                super::goal::Replace::Continue,
                            )
                            .await
                            .map_err(bad)?,
                            None => vec![],
                        };
                        let (id, _) = enqueue_in(&mut tx, co, "chief.ask", &input, opts()).await?;
                        store::attach_job_in(&mut tx, co, &chat_id, seq, &id).await?;
                        if let Some(old) = &replaces {
                            super::goal::replaced_in(&mut tx, &steps, old, &id).await?;
                        }
                        tx.commit().await?;
                        return Ok(answer(&id));
                    }
                    None => {}
                }
            }
            // One answer at a time in a chat.
            let live: Option<String> = sqlx::query_scalar(&format!(
                "select id::text from jobs where company_id = $1::uuid and chat_id = $2 and kind = 'chief.ask' and {}",
                gtm_areas::b::jobs::LIVE
            ))
            .bind(co)
            .bind(&chat_id)
            .fetch_optional(cx.db())
            .await?;
            if live.is_some() {
                // The answer under way may be this same send's, made since the look above (a double click).
                if let Some(k) = key {
                    let mut c = cx.db().acquire().await?;
                    if let Some((_, Some(j))) = store::sent_in(&mut c, co, &chat_id, k).await? {
                        return Ok(answer(&j));
                    }
                }
                return Err(bad(gtm_areas::b::jobs::BUSY_CHAT));
            }
            let ask =
                memory::prepare_ask(cx.db(), co, user, agent, &chat_id, history, &ask).await?;
            // The question, its job, the job's queue entry and the link between them: one commit. A crash keeps all
            // of it or none; a send that loses the race for the chat's one live answer keeps nothing (the screen
            // keeps the words, with Retry).
            let mut tx = cx.db().begin().await?;
            // Continuing a plan's work: only while the plan runs that attempt, under its lock,
            // for every step that owns the stopped answer in the work graph.
            let steps = match &replaces {
                Some(old) => super::goal::claim_replacement_in(
                    &mut tx,
                    co,
                    old,
                    super::goal::Replace::Continue,
                )
                .await
                .map_err(bad)?,
                None => vec![],
            };
            let a = store::append_in(&mut tx, co, &chat_id, "user", &ask, None, key, None).await?;
            if let (true, Some(j)) = (a.dup, &a.job) {
                return Ok(answer(j));
            }
            let (id, _) = enqueue_in(&mut tx, co, "chief.ask", &input, opts()).await?;
            store::attach_job_in(&mut tx, co, &chat_id, a.seq, &id).await?;
            if let Some(old) = &replaces {
                super::goal::replaced_in(&mut tx, &steps, old, &id).await?;
            }
            tx.commit().await?;
            Ok(answer(&id))
        }
        // Past chats: rename, archive (or bring back), delete for good. Only the person's own.
        "chief.renameChat" => {
            gtm_areas::b::chat_store::rename(
                cx.db(),
                cx.co(),
                &cx.s.user.id,
                &sv(g(b, "chatId")),
                &sv(g(b, "title")),
            )
            .await?;
            Ok(json!({ "ok": true }))
        }
        "chief.archiveChat" => {
            let on = g(b, "archived").as_bool().unwrap_or(true);
            gtm_areas::b::chat_store::archive(
                cx.db(),
                cx.co(),
                &cx.s.user.id,
                &sv(g(b, "chatId")),
                on,
            )
            .await?;
            Ok(json!({ "ok": true }))
        }
        "chief.deleteChat" => {
            gtm_areas::b::chat_store::delete(cx.db(), cx.co(), &cx.s.user.id, &sv(g(b, "chatId")))
                .await?;
            Ok(json!({ "ok": true }))
        }
        "chief.memoryPin" => {
            let on = g(b, "pinned").as_bool().unwrap_or(true);
            gtm_areas::b::memory::pin(cx.db(), cx.co(), &cx.s.user.id, &sv(g(b, "id")), on).await?;
            Ok(json!({ "ok": true }))
        }
        "chief.askDone" => {
            // The answer whole: a long one is paged on screen, never cut here.
            let text = g(b, "text").as_str().map(str::to_owned);
            let err = g(b, "error").as_str().map(|t| js::slice(t, 300));
            let by = g(b, "by")
                .as_str()
                .map(js::trim)
                .filter(|x| !x.is_empty())
                .map_or_else(|| "Claude Code".to_owned(), |x| js::slice(x, 80));
            let done = text.is_some();
            let r: Option<String> = sqlx::query_scalar(
                "update jobs set state = $4, done_at = now(), progress = progress || jsonb_build_object('text', $5::text, 'by', $8::text), note = $6, error = $7, provider = $9
                   where company_id = $1::uuid and id = $2::uuid and created_by = $3::uuid and kind = 'chief.ask' and input->>'via' = 'desktop' and state = 'running' returning id::text",
            )
            .bind(cx.co())
            .bind(sv(g(b, "id")))
            .bind(&cx.s.user.id)
            .bind(if done { "done" } else { "failed" })
            .bind(text.clone().unwrap_or_default())
            .bind(done.then(|| format!("Answered on your computer: {by}")))
            .bind(err)
            .bind(&by)
            .bind(format!("Your {}", by.split(" · ").next().unwrap_or("")))
            .fetch_optional(cx.db())
            .await?;
            if r.is_none() {
                return Err(bad("That question was already answered"));
            }
            Ok(json!({ "ok": true }))
        }
        // Company › Memory: the notes every agent reads.
        "chief.memoryEdit" => {
            gtm_areas::b::memory::edit(
                cx.db(),
                cx.co(),
                &cx.s.user.id,
                &sv(g(b, "id")),
                &sv(g(b, "text")),
            )
            .await?;
            Ok(json!({ "ok": true }))
        }
        "chief.memoryForget" => {
            gtm_areas::b::memory::forget_note(cx.db(), cx.co(), &cx.s.user.id, &sv(g(b, "id")))
                .await?;
            Ok(json!({ "ok": true }))
        }
        "chief.memoryAdd" => {
            let agent = g(b, "agent").as_str().filter(|a| AGENT_KEYS.contains(a));
            gtm_areas::b::memory::add(cx.db(), cx.co(), &cx.s.user.id, &sv(g(b, "text")), agent)
                .await?;
            Ok(json!({ "ok": true }))
        }
        "frame.createTeamChat" => create_team_chat(cx, b).await,
        "frame.postInChat" => {
            let msgs = g(b, "msgs").as_array().cloned().unwrap_or_default();
            let thread = Some(g(b, "thread"))
                .filter(|t| js::truthy(t))
                .map(js::string);
            insert_msgs(cx, &sv(g(b, "chatId")), &msgs, thread).await?;
            Ok(json!({ "ok": true }))
        }
        "frame.updateChat" => {
            let p = g(b, "patch");
            let id = sv(g(b, "id"));
            chat(cx, &id).await?;
            let list = |v: &Value| {
                v.as_array()
                    .map(|a| a.iter().map(js::string).collect::<Vec<_>>())
            };
            sqlx::query("update team_chats set name = coalesce($3, name), goal = coalesce($4::jsonb, goal), people = coalesce($5, people), agents = coalesce($6, agents) where company_id = $1::uuid and id = $2")
                .bind(cx.co())
                .bind(&id)
                .bind(g(p, "name").as_str().map(|n| js::slice(n, 80)))
                .bind(Some(g(p, "goal")).filter(|v| js::truthy(v)).map(gtm_areas::wh::store::stringify))
                .bind(list(g(p, "people")))
                .bind(list(g(p, "agents")))
                .execute(cx.db())
                .await?;
            Ok(json!({ "ok": true }))
        }
        "frame.approveInChat" => approve_in_chat(cx, b).await,
        "frame.markChatRead" => {
            let id = sv(g(b, "id"));
            // Reading a chat that isn't there (an old link) changes nothing: not an error.
            if chat_exists(cx, &id).await? && cx.s.user.id != "demo" {
                mark_read(cx, &id).await?;
            }
            Ok(json!({ "ok": true }))
        }
        "frame.askInChat" => {
            let c = chat(cx, &sv(g(b, "chatId"))).await?;
            let agent = sv(g(b, "agent"));
            if !c.agents.contains(&agent) && agent != "chief" {
                return Err(bad("That agent isn't in this chat"));
            }
            let ask = sv(g(b, "ask"));
            if let Some(why) = gtm_areas::b::chat_store::too_long(&ask) {
                return Err(bad(why));
            }
            // The post queued it already (an older screen still asks): the same job, never a second answer.
            let mut tx = cx.db().begin().await?;
            queue_answer(&mut tx, cx, &c.id, &sv(g(b, "msgId")), &agent, &ask).await?;
            tx.commit().await?;
            Ok(json!({ "ok": true }))
        }
        _ => Err(AErr::Other(format!("no action {name}"))),
    }
}

/// What a placeholder says when its answer can't come: it never stays Thinking.
pub const NO_ANSWER: &str = "I couldn't answer that. Ask me again.";

/// Team-chat placeholders that can't get an answer any more, mended on every sweep: one whose
/// answer job failed or was cancelled, and one with no answer job at all after two minutes (posted before answers
/// were queued with the post). Each then says so instead of Thinking for good; open tabs hear it. Returns how many.
pub async fn mend_placeholders(db: &gtm_db::PgPool) -> Result<usize, sqlx::Error> {
    let fixed: Vec<(String, String)> = sqlx::query_as(
        "update chat_messages m set thinking = false, text = $1
          where m.thinking
            and (exists (select 1 from jobs j where j.company_id = m.company_id and j.kind = 'chief.chatAnswer'
                           and j.input->>'chatId' = m.chat_id and j.input->>'msgId' = m.id
                           and j.state in ('failed', 'cancelled'))
                 or (m.created_at < now() - interval '2 minutes'
                     and not exists (select 1 from jobs j where j.company_id = m.company_id and j.kind = 'chief.chatAnswer'
                                       and j.input->>'chatId' = m.chat_id and j.input->>'msgId' = m.id
                                       and j.state not in ('failed', 'cancelled'))))
          returning m.company_id::text, m.chat_id",
    )
    .bind(NO_ANSWER)
    .fetch_all(db)
    .await?;
    for (co, chat) in &fixed {
        let sig = json!({ "company": co, "view": "frame.teamChats", "version": 0, "ids": [chat] });
        let _ = sqlx::query("select pg_notify('gtm_changed', $1)")
            .bind(gtm_areas::wh::store::stringify(&sig))
            .execute(db)
            .await;
    }
    Ok(fixed.len())
}

async fn create_team_chat(cx: &Cx<'_>, b: &Value) -> AR {
    static NON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").expect("re"));
    let mut name = js::slice(js::trim(&sv(g(b, "name"))), 80);
    if name.is_empty() {
        name = "Chat".into();
    }
    let s = NON.replace_all(&name.to_lowercase(), "-").into_owned();
    let s = s.strip_prefix('-').unwrap_or(&s);
    let s = s.strip_suffix('-').unwrap_or(s);
    let slug = if s.is_empty() {
        "chat".to_owned()
    } else {
        s.to_owned()
    };
    let members: Vec<String> = company_people(cx.db(), cx.co())
        .await?
        .iter()
        .map(|p| js::string(&p["id"]))
        .collect();
    let mut people: Vec<String> = vec![cx.s.user.id.clone()];
    for p in g(b, "people")
        .as_array()
        .map(|a| a.iter().map(js::string).collect::<Vec<_>>())
        .unwrap_or_default()
    {
        if !people.contains(&p) {
            people.push(p);
        }
    }
    people.retain(|p| members.contains(p) || *p == cx.s.user.id);
    let agents: Vec<String> = g(b, "agents")
        .as_array()
        .map(|a| a.iter().take(20).map(js::string).collect())
        .unwrap_or_default();
    let goal = g(b, "goal");
    let mut tx = cx.db().begin().await?;
    let mut id = slug.clone();
    let mut n = 2;
    loop {
        let taken: Option<i32> =
            sqlx::query_scalar("select 1 from team_chats where company_id = $1::uuid and id = $2")
                .bind(cx.co())
                .bind(&id)
                .fetch_optional(&mut *tx)
                .await?;
        if taken.is_none() {
            break;
        }
        id = format!("{slug}-{n}");
        n += 1;
    }
    sqlx::query("insert into team_chats (company_id, id, name, goal, people, agents, created_by) values ($1::uuid, $2, $3, $4::jsonb, $5, $6, $7::uuid)")
        .bind(cx.co())
        .bind(&id)
        .bind(&name)
        .bind(js::truthy(goal).then(|| gtm_areas::wh::store::stringify(goal)))
        .bind(&people)
        .bind(&agents)
        .bind(cx.user_id())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    let mut out = Map::new();
    out.insert("id".into(), json!(id));
    out.insert("name".into(), json!(name));
    if js::truthy(goal) {
        out.insert("goal".into(), goal.clone());
    }
    out.insert("people".into(), json!(people));
    out.insert("agents".into(), json!(agents));
    out.insert("msgs".into(), json!([]));
    Ok(Value::Object(out))
}

async fn approve_in_chat(cx: &Cx<'_>, b: &Value) -> AR {
    let (chat_id, msg_id) = (sv(g(b, "chatId")), sv(g(b, "msgId")));
    let ev: Option<Option<Value>> = sqlx::query_scalar(
        "select event from chat_messages where company_id = $1::uuid and chat_id = $2 and id = $3",
    )
    .bind(cx.co())
    .bind(&chat_id)
    .bind(&msg_id)
    .fetch_optional(cx.db())
    .await?;
    let ev = ev.flatten().unwrap_or(Value::Null);
    if g(&ev, "k").as_str() != Some("approve") {
        return Err(bad("Nothing to approve there"));
    }
    if js::truthy(g(&ev, "done")) {
        return Err(bad(format!("Already done: {}", js::string(g(&ev, "done")))));
    }
    // A yes days later: checked first, and the card updated when something differs.
    if let Some(why) = super::recheck::team_before_yes(cx, &chat_id, &msg_id, &ev).await? {
        return Err(bad(format!(
            "Not run yet. {}. Look at the card again.",
            why.trim_end_matches('.')
        )));
    }
    // Claimed once: two windows approving at once run it once; the second is told it's going.
    let claimed: Option<String> = sqlx::query_scalar(
        "update chat_messages set event = event || jsonb_build_object('claimed', $4::text)
          where company_id = $1::uuid and chat_id = $2 and id = $3 and coalesce(event->>'done', '') = '' and coalesce(event->>'claimed', '') = ''
         returning id",
    )
    .bind(cx.co())
    .bind(&chat_id)
    .bind(&msg_id)
    .bind(&cx.s.user.id)
    .fetch_optional(cx.db())
    .await?;
    if claimed.is_none() {
        return Err(bad("Already being approved"));
    }
    // The card's real action runs now, as the person approving: their role must allow it (as for a click). A record
    // before it goes out: a crash before the end says "may have gone out" instead of running it again.
    let mut job_id: Option<String> = None;
    let action = g(&ev, "action");
    if js::truthy(action) {
        let effect = format!("chat:{chat_id}:{msg_id}");
        // A quit waits for it: it isn't cut on its way out.
        let _out = gtm_jobs::hold();
        super::runs::effect_begin(cx.db(), &effect, cx.co(), None, &js::tpl(g(action, "name")))
            .await?;
        let out = super::run_as_click(
            cx,
            &js::tpl(g(action, "name")),
            g(action, "body"),
            "approve",
        )
        .await;
        super::runs::effect_done(cx.db(), &effect, out.is_ok()).await;
        let out = match out {
            Ok(o) => o,
            Err(e) => {
                // Didn't run: the card can be approved again.
                let _ = sqlx::query("update chat_messages set event = event - 'claimed' where company_id = $1::uuid and chat_id = $2 and id = $3")
                    .bind(cx.co())
                    .bind(&chat_id)
                    .bind(&msg_id)
                    .execute(cx.db())
                    .await;
                let _ = sqlx::query("delete from side_effects where key = $1")
                    .bind(&effect)
                    .execute(cx.db())
                    .await;
                return Err(e);
            }
        };
        job_id = g(&out, "jobId").as_str().map(str::to_owned);
    }
    let by = if cx.s.user.name.is_empty() {
        cx.s.user.email.split('@').next().unwrap_or("").to_owned()
    } else {
        cx.s.user.name.clone()
    };
    let given = g(b, "done");
    let done = if js::truthy(given) {
        js::string(given)
    } else {
        format!("Approved by {by} · {}", now_label())
    };
    let done = js::slice(&done, 120);
    sqlx::query("update chat_messages set event = event || jsonb_build_object('done', $4::text) where company_id = $1::uuid and chat_id = $2 and id = $3")
        .bind(cx.co())
        .bind(&chat_id)
        .bind(&msg_id)
        .bind(&done)
        .execute(cx.db())
        .await?;
    let mut out = Map::new();
    out.insert("ok".into(), json!(true));
    if let Some(j) = job_id.filter(|j| !j.is_empty()) {
        out.insert("jobId".into(), json!(j));
    }
    Ok(Value::Object(out))
}
