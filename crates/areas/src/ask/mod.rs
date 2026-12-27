//! The Ask engine for every agent after Search (LinkedIn › Ask AI, Ask CMO on Home; Node `pipeline/ask/engine.ts`).
//! Same shape as Search's (`search::ask`): a read (our numbers + what the AI makes of them) and one conversation per
//! company and agent, with live steps, a sources trail, questions with options, and actions that run only when
//! pressed. Each agent (a provider in Node) supplies the numbers, the prompts and which actions it may offer.
pub mod cmo;
pub mod linkedin;
pub mod schema;

use crate::competitors::{Comp, net::Net};
use crate::search::{Fail, Search, jre};
use crate::toolkit::js;
use serde_json::{Value, json};
use std::sync::Arc;

/// Who writes: the server's AI (as Search's Ask does on its routes), or the company's writer that competitor
/// research runs with (Node `writeReads` after a LinkedIn read).
#[derive(Clone)]
pub enum Writer {
    Server(Box<Search>),
    Company(Arc<dyn Net>),
}

/// What the engine runs with: the database and LinkedIn snapshots (through `comp`) and the writer.
#[derive(Clone)]
pub struct Ask {
    pub comp: Comp,
    pub writer: Writer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Agent {
    Social,
    Cmo,
}
impl Agent {
    /// Node `PROVIDERS`: only these have an Ask here (Search has its own).
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "social" => Some(Agent::Social),
            "cmo" => Some(Agent::Cmo),
            _ => None,
        }
    }
    /// The key in `ask_reads` / `ask_threads`.
    pub fn key(self) -> &'static str {
        match self {
            Agent::Social => "social",
            Agent::Cmo => "cmo",
        }
    }
    fn system(self) -> &'static str {
        match self {
            Agent::Social => linkedin::SYSTEM,
            Agent::Cmo => cmo::SYSTEM,
        }
    }
    fn steps(self) -> [&'static str; 4] {
        match self {
            Agent::Social => linkedin::STEPS,
            Agent::Cmo => cmo::STEPS,
        }
    }
    /// Kinds and help lines for the actions this agent may offer (make_card is always on offer).
    fn actions(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Agent::Social => linkedin::ACTIONS,
            Agent::Cmo => &[],
        }
    }
    fn valid_action(self, kind: &str, args: &Value) -> bool {
        match self {
            Agent::Social => linkedin::valid_action(kind, args),
            Agent::Cmo => false,
        }
    }
    pub fn has_numbers(self, n: &Value) -> bool {
        match self {
            Agent::Social => linkedin::has_numbers(n),
            // No review until there's real activity (old saved reads have no `ready`, so they don't show either).
            Agent::Cmo => js::truthy(&n["ready"]),
        }
    }
    pub async fn numbers(self, a: &Ask, company: &str) -> Result<Value, Fail> {
        match self {
            Agent::Social => linkedin::numbers(&a.comp, company).await,
            Agent::Cmo => cmo::numbers(&a.comp, company).await,
        }
    }
    async fn read_prompt(self, a: &Ask, n: &Value, company: &str) -> Result<String, Fail> {
        match self {
            Agent::Social => linkedin::read_prompt(&a.comp.db, n, company).await,
            Agent::Cmo => cmo::read_prompt(&a.comp.db, n, company).await,
        }
    }
    fn read_schema(self) -> schema::Sch {
        match self {
            Agent::Social => linkedin::read_schema(),
            Agent::Cmo => cmo::read_schema(),
        }
    }
    fn clean_read(self, r: Value, n: &Value) -> Value {
        match self {
            Agent::Social => linkedin::clean_read(r),
            Agent::Cmo => cmo::clean_read(r, n),
        }
    }
    async fn context(self, a: &Ask, company: &str, read: &Value) -> Result<Context, Fail> {
        match self {
            Agent::Social => linkedin::context(&a.comp, company, read).await,
            Agent::Cmo => cmo::context(&a.comp, company, read).await,
        }
    }
}

/// What the chat reads: prompt lines and the sources trail (ours, not the AI's word for it).
pub struct Context {
    pub lines: Vec<String>,
    pub sources: Vec<Value>,
}

// ---- small JavaScript-alike helpers the providers share ---------------------------------------------------------

/// `${v ?? ""}`.
pub(crate) fn t(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
/// `(v ?? []).join(sep)`.
pub(crate) fn join(v: &Value, sep: &str) -> String {
    arr(v).iter().map(t).collect::<Vec<_>>().join(sep)
}
pub(crate) fn arr(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}
/// `Math.round(v).toLocaleString("en-US")`.
pub(crate) fn nf(v: f64) -> String {
    js::locale(js::round(v))
}
/// `nf` for a value that may be missing ("?").
pub(crate) fn nf_or(v: &Value) -> String {
    if v.is_null() {
        "?".into()
    } else {
        nf(js::to_number(v))
    }
}
/// `${v ?? alt}` for a number.
pub(crate) fn or(v: &Value, alt: &str) -> String {
    if v.is_null() {
        alt.into()
    } else {
        js::string(v)
    }
}
pub(crate) fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}
pub(crate) async fn state_doc(db: &sqlx::PgPool, company: &str, key: &str) -> Result<Value, Fail> {
    Ok(sqlx::query_scalar::<_, Value>(
        "select doc from company_state where company_id = $1 and key = $2",
    )
    .bind(company)
    .bind(key)
    .fetch_optional(db)
    .await?
    .unwrap_or(Value::Null))
}

/// Node `activity(companyId, { limit, agent })` (lib/server/activity.ts): the rows the prompts quote.
pub(crate) async fn activity(
    db: &sqlx::PgPool,
    company: &str,
    limit: i64,
    agent: Option<&str>,
) -> Result<Vec<Value>, Fail> {
    gtm_engine::ledger::ensure_prices(db).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('at', to_char(l.at at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'), 'agent', l.agent,
            'action', l.action_key, 'label', p.label, 'ref', l.ref, 'why', l.why, 'note', l.note, 'credits', l.credits::float8)
           from ledger l left join price_list p on p.action_key = l.action_key
          where l.company_id::text = $1 and l.status in ('reserved', 'settled') and ($3::text is null or l.agent = $3)
            and not (l.credits = 0 and l.usd_cost = 0 and l.status = 'settled' and l.note = '')
          order by l.at desc limit $2",
    )
    .bind(company)
    .bind(limit.min(500))
    .bind(agent)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let agent = t(&r["agent"]);
            json!({
                "at": r["at"],
                "agent": agent,
                "agentLabel": gtm_engine::ledger::agent_label(&agent),
                "label": crate::search::ask_facts::plain_label(&t(&r["action"]), r["label"].as_str(), &t(&r["ref"])),
                "why": if t(&r["why"]).is_empty() { "asked".into() } else { t(&r["why"]) },
                "note": t(&r["note"]),
                "credits": js::jnum(r["credits"].as_f64().unwrap_or(0.)),
            })
        })
        .collect())
}

fn id() -> String {
    let mut b = [0u8; 6];
    getrandom::fill(&mut b).expect("the system random number source failed");
    hex::encode(b)
}
fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
fn not_connected(e: &Fail) -> bool {
    matches!(e, Fail::WriterOff(_))
        || jre("not connected|signed out|not used with WRITER", "i").is_match(&e.message())
}

/// Node `parseJson`: code fences dropped, the outermost `{…}` parsed.
fn parse_json(text: &str) -> Result<Value, String> {
    let t = jre("```(?:json)?", "i").replace_all(text, "");
    let a = t.find('{');
    let b = t.rfind('}');
    match (a, b) {
        (Some(a), Some(b)) if b > a => serde_json::from_str(&t[a..=b]).map_err(|e| e.to_string()),
        _ => Err("no JSON object in the reply".into()),
    }
}

impl Ask {
    pub fn db(&self) -> &sqlx::PgPool {
        &self.comp.db
    }
    async fn write(
        &self,
        company: &str,
        user: &str,
        prompt: &str,
        system: &str,
        timeout_ms: u64,
    ) -> Result<String, Fail> {
        match &self.writer {
            Writer::Server(s) => s.write(prompt, Some(system), timeout_ms).await,
            Writer::Company(net) => net
                .write(user, company, prompt, Some(system), timeout_ms)
                .await
                .map_err(|e| {
                    if e.not_connected {
                        Fail::WriterOff(e.message)
                    } else {
                        Fail::Other(e.message)
                    }
                }),
        }
    }
    /// Node `askJson`: one retry that says what was wrong with the reply.
    async fn ask_json(
        &self,
        company: &str,
        user: &str,
        prompt: &str,
        system: &str,
        sch: &schema::Sch,
        timeout_ms: u64,
    ) -> Result<Value, Fail> {
        let mut reply = self
            .write(company, user, prompt, system, timeout_ms)
            .await?;
        for attempt in 0.. {
            let problem = match parse_json(&reply).and_then(|v| schema::parse(&v, sch)) {
                Ok(v) => return Ok(v),
                Err(p) => p,
            };
            if attempt >= 1 {
                return Err(Fail::Other(format!(
                    "The reply wasn't usable ({})",
                    js::slice(&problem, 160)
                )));
            }
            reply = self
                .write(
                    company,
                    user,
                    &format!(
                        "{prompt}\n\nYour last reply couldn't be used: {problem}. Reply again with only the JSON object."
                    ),
                    system,
                    timeout_ms,
                )
                .await?;
        }
        unreachable!()
    }

    // ---- The read ---------------------------------------------------------------------------------------------

    /// Node `getReadOf`: `{ read, status, error, at }` or None.
    pub async fn get_read(&self, p: Agent, company: &str) -> Result<Option<Value>, Fail> {
        Ok(sqlx::query_scalar("select jsonb_build_object('read', read, 'status', status, 'error', error, 'at', to_char(at at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"')) from ask_reads where company_id = $1 and agent = $2")
            .bind(company)
            .bind(p.key())
            .fetch_optional(self.db())
            .await?)
    }
    async fn save_read(
        &self,
        p: Agent,
        company: &str,
        read: &Value,
        status: &str,
        error: Option<&str>,
    ) -> Result<(), Fail> {
        sqlx::query("insert into ask_reads (company_id, agent, read, status, error, at) values ($1, $2, $3, $4, $5, now())
           on conflict (company_id, agent) do update set read = excluded.read, status = excluded.status, error = excluded.error, at = now()")
            .bind(company)
            .bind(p.key())
            .bind(read)
            .bind(status)
            .bind(error)
            .execute(self.db())
            .await?;
        Ok(())
    }

    /// Node `writeReadOf`: today's numbers, then what the AI makes of them. A failed rewrite keeps the last good read.
    pub async fn write_read(&self, p: Agent, company: &str, user: &str) -> Result<Value, Fail> {
        let numbers = p.numbers(self, company).await?;
        let prev = self
            .get_read(p, company)
            .await?
            .map(|r| r["read"].clone())
            .unwrap_or(Value::Null);
        let base = json!({ "numbers": numbers, "ai": prev["ai"], "writtenAt": prev["writtenAt"] });
        if !p.has_numbers(&numbers) {
            self.save_read(p, company, &base, "done", None).await?;
            return Ok(base);
        }
        self.save_read(p, company, &base, "writing", None).await?;
        let kind = format!("read:{}", p.key());
        let db = self.db();
        use crate::competitors::search_research::{end_progress, start_progress, step_done};
        start_progress(
            db,
            company,
            &kind,
            &[
                "Reading the numbers".into(),
                "Comparing with competitors".into(),
                "Writing on your AI".into(),
                "Checking against your data".into(),
            ],
        )
        .await;
        step_done(db, company, &kind, 0).await;
        step_done(db, company, &kind, 1).await;
        let run = async {
            let prompt = p.read_prompt(self, &numbers, company).await?;
            self.ask_json(
                company,
                user,
                &prompt,
                p.system(),
                &p.read_schema(),
                300_000,
            )
            .await
        };
        match run.await {
            Ok(r) => {
                step_done(db, company, &kind, 2).await;
                let read = json!({ "numbers": numbers, "ai": p.clean_read(r, &numbers), "writtenAt": now() });
                self.save_read(p, company, &read, "done", None).await?;
                step_done(db, company, &kind, 3).await;
                end_progress(db, company, &kind, "done").await;
                Ok(read)
            }
            Err(e) => {
                end_progress(db, company, &kind, "failed").await;
                let off = not_connected(&e);
                let status = if js::truthy(&base["ai"]) {
                    "done"
                } else if off {
                    "waiting_ai"
                } else {
                    "failed"
                };
                self.save_read(
                    p,
                    company,
                    &base,
                    status,
                    Some(if off {
                        "Connect your AI in Settings › Your AI to get the read"
                    } else {
                        "That didn't work this time. Try again in a few minutes."
                    }),
                )
                .await?;
                Ok(base)
            }
        }
    }

    // ---- The chat ---------------------------------------------------------------------------------------------

    /// Node `threadOf`.
    pub async fn thread(&self, p: Agent, company: &str) -> Result<Vec<Value>, Fail> {
        let v: Option<Value> = sqlx::query_scalar(
            "select messages from ask_threads where company_id = $1 and agent = $2",
        )
        .bind(company)
        .bind(p.key())
        .fetch_optional(self.db())
        .await?;
        Ok(v.map(|v| arr(&v)).unwrap_or_default())
    }
    async fn save_thread(&self, p: Agent, company: &str, msgs: &[Value]) -> Result<(), Fail> {
        sqlx::query("insert into ask_threads (company_id, agent, messages, updated_at) values ($1, $2, $3, now())
           on conflict (company_id, agent) do update set messages = excluded.messages, updated_at = now()")
            .bind(company)
            .bind(p.key())
            .bind(json!(&msgs[msgs.len().saturating_sub(60)..]))
            .execute(self.db())
            .await?;
        Ok(())
    }
    async fn set_steps(&self, p: Agent, company: &str, msg: &str, done: usize) -> Result<(), Fail> {
        let mut msgs = self.thread(p, company).await?;
        let Some(m) = msgs
            .iter_mut()
            .find(|m| m["id"] == msg && js::truthy(&m["pending"]))
        else {
            return Ok(());
        };
        m["steps"] = steps(p, done);
        self.save_thread(p, company, &msgs).await
    }

    /// Node `askOf`: the question and a pending answer now; the answer is written in the background.
    pub async fn ask(
        &self,
        p: Agent,
        company: &str,
        user: &str,
        text: &str,
    ) -> Result<Vec<Value>, Fail> {
        let mut msgs = self.thread(p, company).await?;
        if msgs.iter().any(|m| js::truthy(&m["pending"])) {
            return Ok(msgs);
        }
        let at = now();
        msgs.push(json!({ "id": id(), "role": "me", "text": js::slice(text, 2000), "by": user, "at": at }));
        msgs.push(json!({ "id": id(), "role": "ai", "text": "", "at": at, "pending": true }));
        self.save_thread(p, company, &msgs).await?;
        let (me, co, user) = (self.clone(), company.to_owned(), user.to_owned());
        tokio::spawn(gtm_engine::spend::carry(async move {
            if let Err(e) = me.answer(p, &co, &user).await {
                eprintln!("ask {}: {}", p.key(), e.message());
            }
        }));
        Ok(msgs)
    }

    /// Node `answerOf`: answer the pending message, with steps as it goes.
    pub async fn answer(&self, p: Agent, company: &str, user: &str) -> Result<(), Fail> {
        let msgs = self.thread(p, company).await?;
        let Some(pending) = msgs.iter().find(|m| js::truthy(&m["pending"])) else {
            return Ok(());
        };
        let pid = t(&pending["id"]);
        self.set_steps(p, company, &pid, 0).await?;
        let read = match self.get_read(p, company).await? {
            Some(r) => r["read"].clone(),
            None => {
                json!({ "numbers": p.numbers(self, company).await?, "ai": null, "writtenAt": null })
            }
        };
        self.set_steps(p, company, &pid, 1).await?;
        let ctx = p.context(self, company, &read).await?;
        let cards: Vec<String> = sqlx::query_scalar("select title from todo_cards where company_id = $1 and status = 'open' order by created_at desc limit 10")
            .bind(company)
            .fetch_all(self.db())
            .await?;
        let history: Vec<&Value> = msgs.iter().filter(|m| !js::truthy(&m["pending"])).collect();
        self.set_steps(p, company, &pid, 2).await?;
        let mut lines = ctx.lines.clone();
        lines.push("OPEN TO-DO CARDS:".into());
        if cards.is_empty() {
            lines.push("(none)".into());
        } else {
            lines.extend(cards.iter().map(|c| format!("- {c}")));
        }
        lines.extend(["".into(), "CONVERSATION:".into()]);
        lines.extend(history[history.len().saturating_sub(12)..].iter().map(|m| {
            format!(
                "{}: {}",
                if m["role"] == "me" { "THEM" } else { "YOU" },
                t(&m["text"])
            )
        }));
        lines.extend([
            "".into(),
            "Answer their last message in a few short sentences or bullets, with numbers from above only. If a next step would help, offer at most 2 actions; they run only if they press the button:".into(),
        ]);
        lines.extend(p.actions().iter().map(|(k, h)| format!("- {k} {h}")));
        lines.push(r#"- make_card {"title":"…","saw":"what the data shows","matters":"why","suggest":"what to do"}"#.into());
        lines.push("If a fact about the company would change your advice and it isn't above, ask up to 3 short questions instead of guessing, each with 2-4 options.".into());
        // Drafts for the company's buyers: its "Write in" language, unless the person asks for another.
        lines.push(crate::b::write_in::chat_line_for(self.db(), company).await);
        lines.push(format!(
            r#"JSON: {{"text":"…","used":["which of: {}"],"actions":[{{"kind":"…","label":"button text: verb + object","args":{{}}}}],"questions":[{{"q":"…","options":["…"],"why":"…"}}]}}"#,
            ctx.sources
                .iter()
                .map(|x| t(&x["label"]))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        let prompt = lines.join("\n");
        let reply = match self
            .ask_json(company, user, &prompt, p.system(), &turn_schema(), 180_000)
            .await
        {
            Ok(r) => {
                self.set_steps(p, company, &pid, 3).await?;
                let actions: Vec<Value> = arr(&r["actions"])
                    .into_iter()
                    .filter(|a| {
                        let kind = t(&a["kind"]);
                        if kind == "make_card" {
                            !js::trim(&t(&a["args"]["title"])).is_empty()
                        } else {
                            p.actions().iter().any(|(k, _)| *k == kind)
                                && p.valid_action(&kind, &a["args"])
                        }
                    })
                    .take(2)
                    .map(|a| json!({ "id": id(), "kind": a["kind"], "label": a["label"], "args": a["args"] }))
                    .collect();
                let cited: Vec<String> = arr(&r["used"])
                    .iter()
                    .map(|u| t(u).to_lowercase())
                    .collect();
                let sources: Vec<Value> = ctx
                    .sources
                    .iter()
                    .map(|x| {
                        let first = t(&x["label"])
                            .to_lowercase()
                            .split(' ')
                            .next()
                            .unwrap_or("")
                            .to_owned();
                        let mut x = x.clone();
                        x["cited"] = json!(cited.iter().any(|c| c.starts_with(&first)));
                        x
                    })
                    .collect();
                let questions: Vec<Value> = arr(&r["questions"])
                    .iter()
                    .take(3)
                    .map(|q| json!({ "id": id(), "q": q["q"], "options": arr(&q["options"]).into_iter().take(4).collect::<Vec<_>>(), "why": q["why"] }))
                    .collect();
                let mut m = json!({ "id": pid, "role": "ai", "text": r["text"], "used": r["used"], "actions": actions, "sources": sources });
                if !questions.is_empty() {
                    m["questions"] = json!(questions);
                }
                m["steps"] = steps(p, 4);
                m["at"] = json!(now());
                m
            }
            Err(e) => {
                let off = not_connected(&e);
                if !off {
                    eprintln!("ask answer {}: {}", p.key(), e.message());
                }
                json!({ "id": pid, "role": "ai", "text": if off { "Connect your AI in Settings › Your AI to chat." } else { "That didn't work this time. Ask again in a moment." }, "at": now(), "error": true })
            }
        };
        let mut latest = self.thread(p, company).await?;
        for m in &mut latest {
            if m["id"] == json!(pid) {
                *m = reply.clone();
            }
        }
        self.save_thread(p, company, &latest).await
    }

    /// Node `answerQuestionsOf`: the answers to an AI's questions become the next message.
    pub async fn answer_questions(
        &self,
        p: Agent,
        company: &str,
        user: &str,
        msg: &str,
        items: &[(String, String)],
    ) -> Result<Vec<Value>, Fail> {
        let mut msgs = self.thread(p, company).await?;
        let Some(m) = msgs.iter_mut().find(|m| m["id"] == msg) else {
            return Ok(msgs);
        };
        if arr(&m["questions"]).is_empty() || js::truthy(&m["answered"]) {
            return Ok(msgs);
        }
        m["answered"] = json!(true);
        self.save_thread(p, company, &msgs).await?;
        let text = items
            .iter()
            .map(|(q, a)| format!("{q} {a}"))
            .collect::<Vec<_>>()
            .join("\n");
        self.ask(p, company, user, &text).await
    }
}

fn steps(p: Agent, done: usize) -> Value {
    json!(
        p.steps()
            .iter()
            .enumerate()
            .map(|(i, l)| json!({ "label": l, "done": i < done }))
            .collect::<Vec<_>>()
    )
}

/// Node `Turn`: lenient on counts (a reply with 3 actions isn't thrown away); the first valid 2 actions and
/// 3 questions are kept.
fn turn_schema() -> schema::Sch {
    use schema::*;
    obj(vec![
        ("text", s(1, 2500)),
        ("used", arr_or(s(0, usize::MAX), 6)),
        (
            "actions",
            arr_or(
                obj(vec![
                    ("kind", s(0, usize::MAX)),
                    ("label", s(1, 120)),
                    ("args", Sch::Rec),
                ]),
                8,
            ),
        ),
        (
            "questions",
            arr_or(
                obj(vec![
                    ("q", s(1, 160)),
                    ("options", arr(s(1, 60), 2, 6)),
                    ("why", s_or(160, "")),
                ]),
                6,
            ),
        ),
    ])
}

/// Node's `writeReads(companyId, userId)` after a LinkedIn read: LinkedIn's read and the CMO's review, on the
/// company's writer. Errors are logged, never raised.
pub async fn write_reads(c: &Comp, company: &str, user: Option<&str>) {
    let a = Ask {
        comp: c.clone(),
        writer: Writer::Company(c.net.clone()),
    };
    let user = user.unwrap_or("system");
    if let Err(e) = a.write_read(Agent::Social, company, user).await {
        eprintln!("linkedin read: {}", e.message());
    }
    if let Err(e) = a.write_read(Agent::Cmo, company, user).await {
        eprintln!("cmo read: {}", e.message());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_from_a_fenced_reply() {
        assert_eq!(
            parse_json("Sure:\n```json\n{\"a\":1}\n```"),
            Ok(json!({"a":1}))
        );
        assert_eq!(
            parse_json("nothing"),
            Err("no JSON object in the reply".into())
        );
    }
    #[test]
    fn turn_defaults() {
        let v = schema::parse(&json!({"text":"Hi"}), &turn_schema()).expect("valid");
        assert_eq!(
            v,
            json!({"text":"Hi","used":[],"actions":[],"questions":[]})
        );
        assert!(schema::parse(&json!({"text":""}), &turn_schema()).is_err());
    }
}
