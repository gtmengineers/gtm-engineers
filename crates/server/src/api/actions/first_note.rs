//! The Chief of staff's first message in a new company's first chat. It replaces the first run's "Start something" cards.
//!
//! Made from what the app really has, never invented: the confirmed profile (what they sell, buyers, competitors,
//! keywords, topics), the goal picked in the first run, the tools connected and whether a data key is set.
//! - Something still being gathered (the rest of the site, competitors' sites): it says so, and when that work ends
//!   the same chat gets the suggestion (`after_job`).
//! - Facts known: one concrete starting point with its reason, drawn from them.
//! - No tools connected: the connections that matter, linked to Settings › Connections; with no facts at all that
//!   comes first. Tools connect through Composio and data comes from treg: the only place these two names are said
//!   (the owner allowed it here).
//!
//! Also `frame.addCompany`: a second company from the company menu, made, switched to, and set up with the same first
//! run.
use super::{AR, Cx, bad, g, sv};
use gtm_areas::b::{chat_store, profile, records};
use gtm_areas::toolkit::js;
use gtm_core::i18n::tr;
use serde_json::{Value, json};

pub const NAMES: &[&str] = &["chief.firstNote", "frame.addCompany"];

/// Where a first note that waits for gathered facts is kept: `{ chat, pending, lang, followed }`.
const KIND: &str = "frame.FIRST_NOTE";
/// Work that gathers facts after the first run: the rest of the site, competitors' sites.
const GATHER: &[&str] = &["site.readRest", "search.readCompetitors"];
const CONNECTIONS: &str = "/agent?settings=connections";
const DATA: &str = "/agent?settings=providers";

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    match name {
        "chief.firstNote" => first_note(cx, b).await,
        "frame.addCompany" => add_company(cx, b).await,
        _ => Err(super::AErr::Other(format!("no action {name}"))),
    }
}

/// What the first note is made from (all read from the company's own records).
#[derive(Debug, Default, Clone)]
pub struct Facts {
    pub name: String,
    pub site: String,
    pub sell: String,
    pub buyer: String,
    /// Competitors the site names itself (never a guess).
    pub rivals: Vec<String>,
    pub keyword: String,
    pub topic: String,
    /// The first run's goal: demos · search · compete · other, and the words picked.
    pub goal_kind: String,
    pub goal: String,
    /// The CRM picked in the first run (a tool id), if a real one.
    pub crm: String,
    /// Tools connected (tool ids).
    pub connected: Vec<String>,
    /// A data key (or saved data source) is set.
    pub data: bool,
    /// Still gathering: (pages read, pages listed) of the rest of the site, when that's what's going.
    pub reading: Option<(i64, i64)>,
    pub gathering: bool,
}

fn s(v: &Value) -> String {
    v.as_str()
        .map(|x| js::trim(x).to_owned())
        .unwrap_or_default()
}
fn first_str(v: &Value) -> String {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|x| if x.is_string() { s(x) } else { s(&x["name"]) })
        .find(|x| !x.is_empty())
        .unwrap_or_default()
}
/// A part cut at a word with "…", never mid-word.
fn clip(x: &str, n: usize) -> String {
    let x = x.trim();
    if x.chars().count() <= n {
        return x.to_owned();
    }
    let head: String = x.chars().take(n.saturating_sub(1)).collect();
    let cut = head.rfind(' ').map_or(head.as_str(), |i| &head[..i]);
    format!("{}…", cut.trim_end_matches([',', ';', ':', '.', '-', ' ']))
}

/// The company's facts for the note.
pub async fn facts(db: &gtm_db::PgPool, co: &str) -> Facts {
    let a = profile::load_a(db, co).await;
    let read = gtm_areas::b::site_first::last_read(db, co)
        .await
        .ok()
        .flatten()
        .map(|r| r["facts"].clone())
        .filter(Value::is_object)
        .unwrap_or(Value::Null);
    // The confirmed profile first, else what the last read found.
    let pick = |k: &str| {
        let c = first_str(&a.company[k]);
        if c.is_empty() { first_str(&read[k]) } else { c }
    };
    let mut sell = s(&a.company["pitch"]);
    if sell.is_empty() {
        sell = s(&read["sell"]);
    }
    let buyer = a
        .buyers()
        .first()
        .map(|b| s(&b["name"]))
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| first_str(&read["buyers"]));
    let comps: Vec<Value> = if a.competitors.is_empty() {
        read["competitors"].as_array().cloned().unwrap_or_default()
    } else {
        a.competitors.clone()
    };
    let rivals: Vec<String> = comps
        .iter()
        .filter(|c| c["guess"] != json!(true))
        .map(|c| s(&c["name"]))
        .filter(|n| !n.is_empty())
        .collect();
    let welcome: Value = records::of_kind(db, co, "setup.chief.welcome")
        .await
        .ok()
        .and_then(|r| r.first().and_then(|r| r.doc.get("value").cloned()))
        .unwrap_or(Value::Null);
    let crm = match s(&welcome["crm"]).as_str() {
        "hubspot" => "hubspot",
        "salesforce" => "salesforce",
        "zoho" => "zoho-crm",
        "" => "",
        // No CRM yet, or one we don't connect: HubSpot isn't asked for.
        _ => "none",
    }
    .to_owned();
    let connected: Vec<String> = sqlx::query_scalar(
        "select tool_key from connections where company_id::text = $1 and status = 'active'",
    )
    .bind(co)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    let gathering: bool = sqlx::query_scalar(
        "select exists (select 1 from jobs where company_id::text = $1 and kind = any($2) and state in ('queued', 'running'))",
    )
    .bind(co)
    .bind(GATHER)
    .fetch_one(db)
    .await
    .unwrap_or(false);
    let reading = if gathering {
        sqlx::query_as::<_, (i64, i64)>(
            "select coalesce((doc->'value'->>'done')::bigint, 0), coalesce((doc->'value'->>'total')::bigint, 0)
               from wh.records where company_id::text = $1 and kind = $2 and key = '=' and coalesce(doc->'value'->>'state', '') <> 'done'",
        )
        .bind(co)
        .bind(gtm_areas::b::site_rest::KIND)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .filter(|(_, total)| *total > 0)
    } else {
        None
    };
    Facts {
        name: a.name(),
        site: a.site(),
        sell,
        buyer,
        rivals,
        keyword: pick("keywords"),
        topic: pick("topics"),
        goal_kind: s(&welcome["goalKind"]),
        goal: s(&welcome["goal"]),
        crm,
        connected,
        data: gtm_areas::b::coworker::data_ready(co),
        reading,
        gathering,
    }
}

/// "Clay", "Clay and Apollo".
fn names(lang: &str, n: &[String]) -> String {
    match n {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => tr(lang, "{a} and {b}", &[("a", a), ("b", b)]),
        [a, b, ..] => tr(lang, "{a}, {b} and others", &[("a", a), ("b", b)]),
    }
}

/// The one starting point and why, from the facts (None when there's nothing to go on).
fn start(lang: &str, f: &Facts) -> Option<(String, String)> {
    let kw = clip(&f.keyword, 60);
    let topic = clip(&f.topic, 60);
    let buyer = clip(&f.buyer, 50);
    let rivals = (1..=2)
        .contains(&f.rivals.len())
        .then(|| names(lang, &f.rivals));
    let by_goal = match f.goal_kind.as_str() {
        "compete" => rivals.clone().map(|r| {
            (
                tr(lang, "talking points for when buyers bring up {rival}", &[("rival", &r)]),
                tr(lang, "Your site compares you with {rival}, so your buyers are already weighing the two.", &[("rival", &r)]),
            )
        }),
        "search" if !kw.is_empty() => Some(if f.data {
            (
                tr(lang, "an article for “{keyword}”", &[("keyword", &kw)]),
                tr(lang, "“{keyword}” is the search your site is built around. I'll show you who ranks for it first, with the price before anything paid runs.", &[("keyword", &kw)]),
            )
        } else {
            (
                tr(lang, "a LinkedIn post on “{keyword}”", &[("keyword", &kw)]),
                tr(lang, "“{keyword}” is the search your site is built around. A post on it needs only your AI; the article follows once search data is on.", &[("keyword", &kw)]),
            )
        }),
        "demos" if !buyer.is_empty() => Some((
            tr(lang, "a week of LinkedIn posts for {buyer}", &[("buyer", &buyer)]),
            tr(lang, "{buyer} are who your site speaks to, and posts start conversations without any paid data.", &[("buyer", &buyer)]),
        )),
        _ => None,
    };
    by_goal
        .or_else(|| {
            rivals.map(|r| {
                (
                    tr(lang, "talking points for when buyers bring up {rival}", &[("rival", &r)]),
                    tr(lang, "Your site compares you with {rival}, so your buyers are already weighing the two.", &[("rival", &r)]),
                )
            })
        })
        .or_else(|| {
            (!topic.is_empty()).then(|| {
                (
                    tr(lang, "a LinkedIn post on {topic}", &[("topic", &topic)]),
                    tr(lang, "Your site writes most about {topic}, and a post needs nothing but your AI.", &[("topic", &topic)]),
                )
            })
        })
        .or_else(|| {
            (!buyer.is_empty()).then(|| {
                (
                    tr(lang, "a week of LinkedIn posts for {buyer}", &[("buyer", &buyer)]),
                    tr(lang, "{buyer} are who your site speaks to, and posts start conversations without any paid data.", &[("buyer", &buyer)]),
                )
            })
        })
        .or_else(|| {
            let sell = clip(&f.sell, 90);
            (!sell.is_empty()).then(|| {
                (
                    tr(lang, "a LinkedIn post on what you do: {sell}", &[("sell", &sell)]),
                    tr(lang, "It's the clearest thing your site says, and a post needs nothing but your AI.", &[]),
                )
            })
        })
}

/// The tools that matter most for this company, in order (at most 3), with why each one helps.
fn wanted(lang: &str, f: &Facts) -> Vec<(String, String)> {
    let mut ids: Vec<&str> = vec![];
    if !f.crm.is_empty() && f.crm != "none" {
        ids.push(&f.crm);
    }
    match f.goal_kind.as_str() {
        "search" => ids.extend(["search-console", "analytics", "linkedin"]),
        "demos" => ids.extend(["linkedin", "hubspot", "search-console"]),
        _ => ids.extend(["search-console", "linkedin", "hubspot"]),
    }
    let crm_taken = !f.crm.is_empty();
    let mut out = vec![];
    for id in ids {
        if out.len() >= 3 || out.iter().any(|(k, _): &(String, String)| k == id) {
            continue;
        }
        if id == "hubspot" && crm_taken && f.crm != "hubspot" {
            continue;
        }
        out.push((id.to_owned(), String::new()));
    }
    out.into_iter()
        .filter(|(id, _)| !f.connected.iter().any(|c| c == id))
        .map(|(id, _)| {
            let (label, why) = match id.as_str() {
                "hubspot" => (
                    "HubSpot",
                    tr(
                        lang,
                        "your won deals show me which accounts look like your best customers",
                        &[],
                    ),
                ),
                "salesforce" => (
                    "Salesforce",
                    tr(
                        lang,
                        "your won deals show me which accounts look like your best customers",
                        &[],
                    ),
                ),
                "zoho-crm" => (
                    "Zoho CRM",
                    tr(
                        lang,
                        "your won deals show me which accounts look like your best customers",
                        &[],
                    ),
                ),
                "search-console" => (
                    "Google Search Console",
                    tr(
                        lang,
                        "the searches that already bring people to your site",
                        &[],
                    ),
                ),
                "analytics" => (
                    "Google Analytics",
                    tr(lang, "which pages turn visits into sign-ups", &[]),
                ),
                _ => ("LinkedIn", tr(lang, "so I can post what you approve", &[])),
            };
            (label.to_owned(), why)
        })
        .collect()
}

/// The note: (Markdown, still gathering). `again`: the follow-up once gathering has ended.
pub fn compose(lang: &str, f: &Facts, again: bool) -> (String, bool) {
    let mut parts: Vec<String> = vec![];
    let company = if f.name.is_empty() || f.name == "New company" {
        tr(lang, "your company", &[])
    } else {
        f.name.clone()
    };
    let site = if f.site.is_empty() {
        tr(lang, "your site", &[])
    } else {
        f.site.clone()
    };
    let pending = f.gathering && !again;
    let rec = start(lang, f);
    let tools = wanted(lang, f);
    let no_tools = f.connected.is_empty();
    if pending {
        let mut line = match f.reading {
            Some((done, total)) => tr(
                lang,
                "I'm still reading the rest of {site}: {done} of {total} pages so far.",
                &[
                    ("site", &site),
                    ("done", &done.to_string()),
                    ("total", &total.to_string()),
                ],
            ),
            None => tr(
                lang,
                "I'm still reading {site} and the sites around it.",
                &[("site", &site)],
            ),
        };
        if !f.rivals.is_empty() {
            let r = names(lang, &f.rivals.iter().take(3).cloned().collect::<Vec<_>>());
            line.push(' ');
            line.push_str(&tr(
                lang,
                "I'm also looking at the competitors it names: {names}.",
                &[("names", &r)],
            ));
        }
        line.push(' ');
        line.push_str(&tr(
            lang,
            "I'll come back to this chat with where I'd start once that's done.",
            &[],
        ));
        parts.push(line);
    } else if let Some((what, why)) = &rec {
        let lead = if again {
            tr(lang, "I've finished reading {site}.", &[("site", &site)]) + " "
        } else {
            String::new()
        };
        let goal = if f.goal.is_empty() {
            tr(
                lang,
                "Here's where I'd start: **{what}**.",
                &[("what", what)],
            )
        } else {
            tr(
                lang,
                "You said “{goal}” matters most this quarter, so here's where I'd start: **{what}**.",
                &[("goal", &clip(&f.goal, 80)), ("what", what)],
            )
        };
        let mut ask = tr(lang, "Want me to start on it?", &[]);
        // More demos is an outcome: the whole plan across channels is one word away (broad goals).
        if f.goal_kind == "demos" {
            ask.push(' ');
            ask.push_str(&tr(
                lang,
                "Or say “plan it” and I'll plan it across channels: search, LinkedIn, outbound and more.",
                &[],
            ));
        }
        parts.push(format!("{lead}{goal} {why} {ask}"));
    }
    // The follow-up doesn't say the connections and the data key a second time in the same chat.
    let said = again && rec.is_some();
    if no_tools && !tools.is_empty() && !said {
        let head = if rec.is_none() && !pending {
            tr(
                lang,
                "I don't know enough about {company} yet to say where to start. First, I'd like you to connect these so I can get started:",
                &[("company", &company)],
            )
        } else {
            tr(
                lang,
                "To go further than writing, connect these first:",
                &[],
            )
        };
        let list: Vec<String> = tools
            .iter()
            .map(|(label, why)| format!("- [{label}]({CONNECTIONS}): {why}"))
            .collect();
        parts.push(format!("{head}\n{}", list.join("\n")));
        parts.push(tr(lang, "Your tools connect through Composio: you sign in to each one on its own page, in [Settings › Connections]({link}).", &[("link", CONNECTIONS)]));
    }
    if said {
    } else if !f.data {
        parts.push(tr(lang, "Search, company and competitor data comes from treg. Add your data key in [Settings › Where data comes from]({link}) and I'll use it, with the price shown before anything paid runs.", &[("link", DATA)]));
    } else if !again {
        parts.push(tr(
            lang,
            "Search, company and competitor data comes from treg, and your data key is set.",
            &[],
        ));
    }
    if parts.is_empty() || (rec.is_none() && !pending && !no_tools) {
        parts.insert(
            0,
            tr(
                lang,
                "Tell me what matters most this quarter and I'll plan where to start.",
                &[],
            ),
        );
    }
    (parts.join("\n\n"), pending)
}

async fn notify(db: &gtm_db::PgPool, co: &str) {
    let _ =
        sqlx::query("select pipeline.notify_views($1::uuid, array['chief.chat', 'chief.asks'])")
            .bind(co)
            .execute(db)
            .await;
}

async fn say_in(
    db: &gtm_db::PgPool,
    co: &str,
    chat: &str,
    text: &str,
    key: &str,
) -> Result<(), gtm_areas::b::Error> {
    let mut tx = db.begin().await?;
    chat_store::append_in(&mut tx, co, chat, "assistant", text, None, Some(key), None).await?;
    tx.commit().await?;
    notify(db, co).await;
    Ok(())
}

/// `chief.firstNote { chat?, post? }` → `{ text, pending }`. With a chat (and `post` not false) the note is said in it,
/// once; a note still waiting for gathered facts is followed up in that chat when the work ends.
async fn first_note(cx: &Cx<'_>, b: &Value) -> AR {
    // The company's time zone from the browser that set it up, once: its schedules run in it (New York until then).
    let tz = sv(g(b, "tz"));
    if !tz.is_empty() && gtm_areas::competitors::sched::valid_tz(Some(&tz)) == tz {
        sqlx::query("update workspaces set tz = $2 where id::text = $1 and coalesce(tz, '') = ''")
            .bind(cx.co())
            .bind(&tz)
            .execute(cx.db())
            .await?;
    }
    let lang = cx.lang();
    let f = facts(cx.db(), cx.co()).await;
    let (text, pending) = compose(lang, &f, false);
    let chat = js::slice(js::trim(&sv(g(b, "chat"))), 80);
    if g(b, "post") != &json!(false) && !chat.is_empty() {
        let user = cx.user_id().unwrap_or("");
        if !chat_store::may_use(cx.db(), cx.co(), &chat, user).await? {
            return Err(bad("That chat isn't yours"));
        }
        chat_store::ensure(cx.db(), cx.co(), &chat, cx.user_id(), "chief").await?;
        say_in(cx.db(), cx.co(), &chat, &text, "first-note").await?;
        records::put_one(
            cx.db(),
            cx.co(),
            "frame",
            KIND,
            json!({ "chat": chat, "pending": pending, "lang": lang, "followed": false }),
        )
        .await?;
    }
    Ok(json!({ "text": text, "pending": pending }))
}

/// After a job ends: a first note waiting for this work says where to start in its chat, once nothing is gathering.
pub async fn after_job(db: &gtm_db::PgPool, co: &str, kind: &str) {
    if !GATHER.contains(&kind) {
        return;
    }
    let Ok(rows) = records::of_kind(db, co, KIND).await else {
        return;
    };
    let Some(v) = rows.first().and_then(|r| r.doc.get("value").cloned()) else {
        return;
    };
    if v["pending"] != json!(true) || v["followed"] == json!(true) {
        return;
    }
    let f = facts(db, co).await;
    if f.gathering {
        return;
    }
    let chat = s(&v["chat"]);
    let lang = gtm_core::i18n::lang_from(Some(&s(&v["lang"])));
    let (text, _) = compose(lang, &f, true);
    if let Err(e) = say_in(db, co, &chat, &text, "first-note-follow-up").await {
        eprintln!("[first note] follow-up: {e}");
        return;
    }
    let mut done = v.clone();
    done["followed"] = json!(true);
    if let Err(e) = records::put_one(db, co, "frame", KIND, done).await {
        eprintln!("[first note] keep: {e}");
    }
}

/// `frame.addCompany { name? }` → `{ id }`: a new company of the person's, in the same group as the one they're in,
/// switched to at once. It opens with the Chief's first run (no website yet), like the first company did. One added
/// before and left halfway is opened again instead of making another.
async fn add_company(cx: &Cx<'_>, b: &Value) -> AR {
    let Some(user) = cx.user_id() else {
        return Err(bad("Sign in first"));
    };
    let name = js::slice(js::trim(&sv(g(b, "name"))), 80);
    let hv = |k: &str| cx.h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("");
    if name.is_empty()
        && let Some(id) = gtm_auth::own::unfinished_companies(cx.db(), user)
            .await?
            .into_iter()
            .next()
    {
        gtm_auth::own::switch_company(cx.db(), hv("cookie"), hv("authorization"), &id).await?;
        return Ok(json!({ "ok": true, "id": id }));
    }
    let name = if name.is_empty() {
        gtm_auth::own::NEW_COMPANY.to_owned()
    } else {
        name
    };
    let mut tx = cx.db().begin().await?;
    let id: String = sqlx::query_scalar(
        "insert into workspaces (name, owner_email, agents, group_id)
         select $1, $2, $3, (select group_id from workspaces where id = $4::uuid) returning id::text",
    )
    .bind(&name)
    .bind(cx.s.user.email.to_lowercase())
    .bind(gtm_auth::own::AGENT_KEYS.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>())
    .bind(cx.co())
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(user)
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    gtm_auth::own::switch_company(cx.db(), hv("cookie"), hv("authorization"), &id).await?;
    Ok(json!({ "ok": true, "id": id }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Facts {
        Facts {
            name: "Acme".into(),
            site: "acme.com".into(),
            ..Default::default()
        }
    }

    #[test]
    fn nothing_known_asks_for_connections_first() {
        let (t, pending) = compose("en", &base(), false);
        assert!(!pending);
        assert!(t.starts_with("I don't know enough about Acme yet"), "{t}");
        assert!(
            t.contains("[Google Search Console](/agent?settings=connections)"),
            "{t}"
        );
        assert!(t.contains("[LinkedIn](/agent?settings=connections)"), "{t}");
        assert!(t.contains("Composio") && t.contains("treg"), "{t}");
        assert!(t.contains("(/agent?settings=providers)"), "{t}");
        assert!(!t.contains("Here's where I'd start"), "{t}");
    }

    #[test]
    fn a_named_competitor_gives_one_start_with_its_reason() {
        let mut f = base();
        f.rivals = vec!["Clay".into()];
        f.goal_kind = "compete".into();
        f.goal = "Win more deals against Clay".into();
        f.connected = vec!["linkedin".into()];
        f.data = true;
        let (t, _) = compose("en", &f, false);
        assert!(
            t.contains("**talking points for when buyers bring up Clay**"),
            "{t}"
        );
        assert!(t.contains("Your site compares you with Clay"), "{t}");
        assert!(t.contains("Win more deals against Clay"), "{t}");
        // Tools connected: no connections list; the data key is set.
        assert!(!t.contains("connect these"), "{t}");
        assert!(t.contains("your data key is set"), "{t}");
    }

    #[test]
    fn guessed_or_many_competitors_are_never_named() {
        let mut f = base();
        f.rivals = vec!["A".into(), "B".into(), "C".into()];
        f.topic = "contract renewals".into();
        let (t, _) = compose("en", &f, false);
        assert!(
            t.contains("**a LinkedIn post on contract renewals**"),
            "{t}"
        );
        assert!(!t.contains("bring up"), "{t}");
    }

    #[test]
    fn a_demos_goal_offers_the_whole_plan_across_channels() {
        let mut f = base();
        f.goal_kind = "demos".into();
        f.buyer = "Heads of legal".into();
        let (t, _) = compose("en", &f, false);
        assert!(
            t.contains("**a week of LinkedIn posts for Heads of legal**"),
            "{t}"
        );
        assert!(t.contains("plan it across channels"), "{t}");
    }

    #[test]
    fn a_search_goal_without_data_starts_with_a_free_post() {
        let mut f = base();
        f.goal_kind = "search".into();
        f.keyword = "contract software".into();
        let (t, _) = compose("en", &f, false);
        assert!(
            t.contains("**a LinkedIn post on “contract software”**"),
            "{t}"
        );
        assert!(
            t.contains("To go further than writing, connect these first:"),
            "{t}"
        );
        assert!(t.contains("Google Analytics"), "{t}");
        f.data = true;
        let (t, _) = compose("en", &f, false);
        assert!(t.contains("**an article for “contract software”**"), "{t}");
    }

    #[test]
    fn still_gathering_says_so_then_follows_up() {
        let mut f = base();
        f.topic = "renewals".into();
        f.rivals = vec!["Clay".into()];
        f.gathering = true;
        f.reading = Some((40, 180));
        let (t, pending) = compose("en", &f, false);
        assert!(pending);
        assert!(
            t.contains("I'm still reading the rest of acme.com: 40 of 180 pages so far."),
            "{t}"
        );
        assert!(t.contains("competitors it names: Clay"), "{t}");
        assert!(t.contains("I'll come back to this chat"), "{t}");
        assert!(!t.contains("Here's where I'd start"), "{t}");
        let (t, pending) = compose("en", &f, true);
        assert!(!pending);
        assert!(t.starts_with("I've finished reading acme.com."), "{t}");
        assert!(t.contains("Here's where I'd start"), "{t}");
        assert!(
            !t.contains("Composio") && !t.contains("treg"),
            "said once: {t}"
        );
    }

    #[test]
    fn the_crm_they_picked_comes_first_and_connected_tools_drop_out() {
        let mut f = base();
        f.crm = "none".into();
        let (t, _) = compose("en", &f, false);
        assert!(!t.contains("HubSpot"), "they said no CRM yet: {t}");
        f.crm = "salesforce".into();
        f.goal_kind = "demos".into();
        let names: Vec<String> = wanted("en", &f).into_iter().map(|x| x.0).collect();
        assert_eq!(names, ["Salesforce", "LinkedIn", "Google Search Console"]);
        f.connected = vec!["linkedin".into()];
        let names: Vec<String> = wanted("en", &f).into_iter().map(|x| x.0).collect();
        assert_eq!(names, ["Salesforce", "Google Search Console"]);
    }
}
