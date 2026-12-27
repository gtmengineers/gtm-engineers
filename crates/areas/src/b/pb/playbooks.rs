//! Playbooks in plain English (the app's `lib/playbooks.ts`): the steps we can run today, and the reader that turns a
//! customer's words into steps tagged can do / partly / not possible, with the reason. It never invents a step.
use super::{
    PLAYS, all_goal_steps, cap_first, goal_name, goal_step_of, goal_steps, obj, pick_plays,
    play_of, play_step, read_goal, s,
};
use crate::toolkit::js;
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use std::sync::LazyLock;

/// The people-playbook steps: `{ id, agent, label, often, cost?, can, note?, needs? }`.
pub static CATALOGUE: LazyLock<Value> = LazyLock::new(|| {
    json!([
        { "id": "src.engagers", "agent": "outbound", "label": "Watch a LinkedIn profile or page: who likes and comments", "often": "Daily", "cost": "$0.01 a person", "can": "yes", "note": "Posts from the last 3 days, new people only" },
        { "id": "src.visitors", "agent": "abm", "label": "Companies visiting your website", "often": "At the team review", "can": "partly", "note": "Connect your website-visitor tool first" },
        { "id": "src.jobChange", "agent": "abm", "label": "Past champions who changed jobs", "often": "Weekly", "cost": "$0.05 a person", "can": "partly", "note": "Not in playbooks yet: ABM's champion play does it today" },
        { "id": "src.hiring", "agent": "abm", "label": "Target accounts hiring for a role", "often": "Weekly", "cost": "$0.02 an account", "can": "partly", "note": "Not in playbooks yet: ABM's hiring signal does it today" },
        { "id": "find.company", "agent": "outbound", "label": "Find each person's company", "often": "Each run", "can": "yes", "note": "From their LinkedIn profile" },
        { "id": "split.internal", "agent": "outbound", "label": "Leave out the page's own employees", "often": "Each run", "can": "yes", "note": "Internal people are counted, never contacted", "needs": ["find.company"] },
        { "id": "judge.icp", "agent": "outbound", "label": "Judge ICP fit and set the tier", "often": "Each run", "can": "yes", "note": "Checked against your ideal customers. Each one sets the tier." },
        { "id": "find.email", "agent": "outbound", "label": "Find work emails", "often": "Each run", "cost": "$0.03 a found email", "can": "yes" },
        { "id": "todo.connect", "agent": "outbound", "label": "Rep to-do: send a LinkedIn connect request", "often": "Each run", "can": "yes", "note": "LinkedIn doesn't allow automatic requests, so your rep gets a to-do to send it" },
        { "id": "todo.email", "agent": "outbound", "label": "Rep's email, written by your AI, approved before it goes", "often": "Each run", "can": "yes", "needs": ["find.email"] },
        { "id": "abm.add", "agent": "abm", "label": "Add the company to ABM and find its buying group", "often": "Each run", "cost": "$0.40 a person found", "can": "yes", "needs": ["judge.icp"] },
        { "id": "ads.air", "agent": "ads", "label": "LinkedIn ads to the buying group (air cover by tier)", "often": "At the team review", "can": "partly", "note": "Targets by job title for now. Named-company targeting comes once LinkedIn approves it.", "needs": ["abm.add"] },
        { "id": "tell.team", "agent": "chief", "label": "Tell the team what the run found (on Work)", "often": "Each run", "can": "yes" },
    ])
});
fn catalogue() -> &'static [Value] {
    CATALOGUE.as_array().map_or(&[], Vec::as_slice)
}
fn catalogue_ids() -> Vec<&'static str> {
    catalogue()
        .iter()
        .filter_map(|c| c["id"].as_str())
        .collect()
}

/// A step by id: a people step, a goal step, or any agent's play (as a step).
pub fn step_of(id: &str) -> Option<Value> {
    catalogue()
        .iter()
        .find(|c| c["id"].as_str() == Some(id))
        .or_else(|| goal_step_of(id))
        .cloned()
        .or_else(|| play_of(id).map(play_step))
}
/// What a step needs before it (its `needs` ids).
fn needs_of(id: &str) -> Vec<String> {
    step_of(id)
        .and_then(|c| c["needs"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(js::tpl)
        .collect()
}

const KIND_WORDS: [(&str, &str); 11] = [
    ("interested", "interested"),
    ("meeting", "wants a meeting"),
    ("more_info", "wants more info"),
    ("price", "asks the price"),
    ("wrong_person", "wrong person"),
    ("not_now", "not now"),
    ("no", "no"),
    ("opt_out", "opted out"),
    ("ooo", "out of office"),
    ("left", "left the company"),
    ("other", "needs a look"),
];
/// "https://www.acme.com/pricing/" → "acme.com/pricing" (the text itself when it isn't a link).
fn host(u: &str) -> String {
    match url::Url::parse(u) {
        Ok(x) => {
            let h = x.host_str().unwrap_or("");
            let h = h.strip_prefix("www.").unwrap_or(h);
            let path = x.path();
            let path = if path == "/" {
                ""
            } else {
                path.strip_suffix('/').unwrap_or(path)
            };
            format!("{h}{path}")
        }
        Err(_) => u.to_owned(),
    }
}
/// A trigger's "When" in one line: "When a deal moves to Demo booked, $5,000 or more". None for an unknown event.
pub fn when_line(w: &Value) -> Option<String> {
    let amt = match w["minAmount"].as_f64().filter(|x| super::tru(*x)) {
        Some(a) => format!(", ${} or more", js::locale(a)),
        None => String::new(),
    };
    let stages: Vec<String> = w["stages"]
        .as_array()
        .map(|a| a.iter().map(js::tpl).collect())
        .unwrap_or_default();
    let st = stages.join(" or ");
    let contains = w["contains"].as_str().filter(|c| !c.is_empty());
    Some(match w["event"].as_str()? {
        "crm.deal.stage" => format!(
            "When a deal moves{}{amt}",
            if st.is_empty() {
                " stage".to_owned()
            } else {
                format!(" to {st}")
            }
        ),
        "crm.deal.created" => format!(
            "When a new deal comes in{}{amt}",
            if st.is_empty() {
                String::new()
            } else {
                format!(" at {st}")
            }
        ),
        "crm.deal.won" => format!("When a deal is won{amt}"),
        "crm.deal.lost" => format!("When a deal is lost{amt}"),
        "webhook" => format!(
            "When a form or webhook arrives{}",
            contains.map_or(String::new(), |c| {
                let field = w["field"]
                    .as_str()
                    .filter(|f| !f.is_empty())
                    .unwrap_or("it");
                format!(", if {field} mentions “{c}”")
            })
        ),
        "reply" => {
            let kinds: Vec<String> = w["intents"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|k| {
                            let k = js::tpl(k);
                            KIND_WORDS
                                .iter()
                                .find(|(x, _)| *x == k)
                                .map_or(k, |(_, v)| (*v).to_owned())
                        })
                        .collect()
                })
                .unwrap_or_default();
            format!(
                "When a reply comes in{}",
                if kinds.is_empty() {
                    String::new()
                } else {
                    format!(": {}", kinds.join(", "))
                }
            )
        }
        "page.changed" => format!(
            "When {} changes{}",
            w["url"]
                .as_str()
                .filter(|u| !u.is_empty())
                .map_or_else(|| "a page".to_owned(), host),
            contains.map_or(String::new(), |c| format!(", if it mentions “{c}”"))
        ),
        _ => return None,
    })
}

/// What each step answers to (`WORDS`); `src.engagers` has its own first-line rule ([`engagers`]).
const WORDS: [(&str, &str); 12] = [
    (
        "src.visitors",
        r"\b(visit\w*|website traffic|on (our|my) (site|website))\b",
    ),
    (
        "src.jobChange",
        r"\b(changed? jobs?|job changes?|new job|moved to a new)\b",
    ),
    ("src.hiring", r"\b(hiring|job posts?|open roles?)\b"),
    (
        "find.company",
        r"\b(which company|their compan(y|ies)|company they|identify[^.]*compan|where they work)\b",
    ),
    (
        "split.internal",
        r"\b(internal|external|own staff|their employees)\b",
    ),
    ("judge.icp", r"\b(icp|fit|qualif\w*|score them)\b"),
    (
        "find.email",
        r"\b(find(ing)? (out )?(their )?(work )?emails?|email address\w*)\b",
    ),
    (
        "todo.connect",
        r"\bconnect(ion)? requests?|\bconnect with\b",
    ),
    (
        "todo.email",
        r"\b(send|write)[^.]{0,30}\bemails?\b|\bemail them\b",
    ),
    (
        "abm.add",
        r"\b(buying (committee|group)|that account|the account|identify(ing)? (that|the) account|abm)\b",
    ),
    ("ads.air", r"\b(ads?|air cover|campaigns?)\b"),
    ("tell.team", r"\b(slack|team chat|tell the team|notify)\b"),
];
static WORD_RES: LazyLock<Vec<(&'static str, regex::Regex)>> = LazyLock::new(|| {
    WORDS
        .iter()
        .map(|(id, p)| (*id, crate::search::jre(p, "i")))
        .collect()
});
/// `src.engagers`: `^(?=.*linkedin)(?=.*\b(engag…|watch\w*)\b)|\b(engagers|likers|commenters)\b`, the lookaheads
/// done by hand (both must start on the first line).
fn engagers(line: &str) -> bool {
    (super::on_first_line(rx!(r"linkedin", "i"), line)
        && super::on_first_line(
            rx!(
                r"\b(engag\w*|lik(e|es|ers)|comment\w*|react\w*|track\w*|watch\w*)\b",
                "i"
            ),
            line,
        ))
        || rx!(r"\b(engagers|likers|commenters)\b", "i").is_match(line)
}
/// The step ids a line names, in `WORDS` order.
fn word_steps(line: &str) -> Vec<String> {
    let mut out = vec![];
    if engagers(line) {
        out.push("src.engagers".to_owned());
    }
    for (id, re) in WORD_RES.iter() {
        if re.is_match(line) {
            out.push((*id).to_owned());
        }
    }
    out
}

/// Things people ask for that we can't do, with what to do instead.
const NOT: [(&str, &str); 5] = [
    (
        r"\b(auto(matically)?|bot)\b[^.]{0,40}\b(connect|message|dm|inmail)",
        "LinkedIn lets no tool send messages or requests: the rep gets a to-do instead",
    ),
    (
        r"\b(dm|inmail|direct message)\b",
        "LinkedIn lets no tool send messages: the rep gets a to-do instead",
    ),
    (
        r"\b(cold call|phone|call them|ring)\b",
        "We can't make calls yet",
    ),
    (
        r"\b(twitter|x\.com|reddit|instagram|tiktok|facebook group)\b",
        "We can only find people on LinkedIn for now",
    ),
    (
        r"\b(comment on|reply to) their posts?\b",
        "Agents don't comment on other people's posts",
    ),
];
static NOT_RES: LazyLock<Vec<regex::Regex>> = LazyLock::new(|| {
    NOT.iter()
        .map(|(p, _)| crate::search::jre(p, "i"))
        .collect()
});
fn not_of(line: &str) -> Option<&'static str> {
    NOT.iter()
        .zip(NOT_RES.iter())
        .find(|(_, re)| re.is_match(line))
        .map(|((_, why), _)| *why)
}

/// The customer's words, one ask per line ("1." lists, bullets, or sentences); at most 30.
pub fn lines_of(text: &str) -> Vec<String> {
    let by_line: Vec<String> = rx!(r"\n+", "")
        .split(text)
        .map(|l| js::trim(&rx!(r"^\s*(\d+[.)]|[-*•])\s*", "").replace(l, "")).to_owned())
        .filter(|l| !l.is_empty())
        .collect();
    let mut out = if by_line.len() > 1 {
        by_line
    } else {
        sentences(text)
            .into_iter()
            .map(|x| js::trim(x).to_owned())
            .filter(|x| !x.is_empty())
            .collect()
    };
    out.truncate(30);
    out
}
/// `text.split(/(?<=[.!?])\s+(?=[A-Z])/)`, its lookarounds done by hand.
fn sentences(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut from = 0;
    let cs: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < cs.len() {
        let (at, c) = cs[i];
        let after_stop = i > 0 && matches!(cs[i - 1].1, '.' | '!' | '?');
        if js::is_ws(c) && after_stop {
            let mut j = i;
            while j < cs.len() && js::is_ws(cs[j].1) {
                j += 1;
            }
            if j < cs.len() && cs[j].1.is_ascii_uppercase() {
                out.push(&text[from..at]);
                from = cs[j].0;
                i = j;
                continue;
            }
        }
        i += 1;
    }
    out.push(&text[from..]);
    out
}
/// The first LinkedIn profile or company link in the text.
pub fn link_in(text: &str) -> Option<String> {
    rx!(
        r"https?:\/\/(www\.)?linkedin\.com\/(in|company)\/[\w%-]+\/?",
        "i"
    )
    .find(text)
    .map(|m| m.as_str().to_owned())
}

/// A playbook step: `{ key, step, says, can, why?, added?, agent }`.
fn pstep(
    key: String,
    step: Option<&str>,
    says: &str,
    can: &Value,
    why: Option<Value>,
    added: bool,
    agent: Option<&Value>,
) -> Value {
    obj(vec![
        ("key", s(key)),
        ("step", Some(step.map_or(Value::Null, |x| json!(x)))),
        ("says", s(says)),
        ("can", Some(can.clone())),
        ("why", why),
        ("added", added.then_some(json!(true))),
        ("agent", Some(agent.cloned().unwrap_or(Value::Null))),
    ])
}
fn no_step(key: String, says: &str, why: &str) -> Value {
    pstep(key, None, says, &json!("no"), s(why), false, None)
}
/// The note as a `why` (`...(c.note ? { why: c.note } : {})`).
fn note_why(c: &Value) -> Option<Value> {
    Some(c["note"].clone()).filter(js::truthy)
}
fn step_id(x: &Value) -> Option<&str> {
    x["step"].as_str()
}

/// Steps a later step needs, added in front of it and said so (the app's splice loop).
fn add_needs(steps: &mut Vec<Value>, have: &mut Vec<String>) {
    let mut k = 0;
    while k < steps.len() {
        let id = step_id(&steps[k]).unwrap_or("").to_owned();
        let need: Vec<String> = needs_of(&id)
            .into_iter()
            .filter(|x| !have.contains(x))
            .collect();
        for nd in need {
            let Some(c) = step_of(&nd) else {
                continue;
            };
            have.push(nd.clone());
            let user = step_of(&id).map_or(String::new(), |u| js::tpl(&u["label"]).to_lowercase());
            steps.insert(
                k,
                pstep(
                    format!("add-{nd}"),
                    Some(&nd),
                    &format!("(added for you: {user} needs it)"),
                    &c["can"],
                    note_why(&c),
                    true,
                    Some(&c["agent"]),
                ),
            );
            k += 1;
        }
        k += 1;
    }
}

/// Words → steps, checked against the catalogue: `{ steps, url?, name, goal? }`. `ai`: the company AI's mapping
/// (`[{ line, steps: [id] }]`); `picked`: plays already picked for a custom goal (`{ steps, missing }`).
pub fn read_playbook(
    text: &str,
    ai: Option<&Value>,
    now: DateTime<Utc>,
    picked: Option<&Value>,
) -> Value {
    let lines = lines_of(text);
    if let Some(goal) = read_goal(text, now) {
        if goal["kind"] == "custom" {
            let pk = match picked {
                Some(p) => p.clone(),
                None => pick_plays(goal["what"].as_str().unwrap_or(text)),
            };
            return json!({ "steps": custom_steps(&goal, &pk), "name": goal_name(&goal, now), "goal": goal });
        }
        // A goal playbook: its kind's steps, in order. Only asks we can't do are added from the lines.
        let has_budget = goal["budget"].as_f64().is_some_and(super::tru);
        let first = lines.first().map_or(text, String::as_str);
        let mut steps: Vec<Value> = goal_steps(goal["kind"].as_str().unwrap_or(""))
            .iter()
            .filter(|c| c["id"] != "g.ads.grow" || has_budget)
            .map(|c| {
                pstep(
                    js::tpl(&c["id"]),
                    c["id"].as_str(),
                    first,
                    &c["can"],
                    note_why(c),
                    false,
                    Some(&c["agent"]),
                )
            })
            .collect();
        for (i, line) in lines.iter().enumerate() {
            if rx!(
                r"(auto(matically)?|bot)[^.]{0,40}(comment|reply|dm|message|follow)",
                "i"
            )
            .is_match(line)
            {
                steps.push(no_step(
                    format!("l{i}-no"),
                    line,
                    "X, LinkedIn and Instagram don't allow automatic messages. You'll get a to-do with drafts ready to send.",
                ));
            }
        }
        return json!({ "steps": steps, "name": goal_name(&goal, now), "goal": goal });
    }
    let url = link_in(text);
    let mut steps: Vec<Value> = vec![];
    let mut have: Vec<String> = vec![];
    let ids_all = catalogue_ids();
    for (i, line) in lines.iter().enumerate() {
        let no = not_of(line);
        let mut ids: Vec<String> = ai
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|x| x["line"].as_f64() == Some(i as f64)))
            .and_then(|x| x["steps"].as_array())
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .filter(|id| step_of(id).is_some())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        if ids.is_empty() {
            ids = word_steps(line);
        }
        if ids.is_empty()
            && rx!(
                r"\b(push|hand|pass)\w*[^.]{0,20}\bsales\b|\bsales (to )?(start|take|step)",
                "i"
            )
            .is_match(line)
        {
            ids = vec!["todo.connect".to_owned()];
        }
        // A line that only repeats steps already in adds nothing.
        if !ids.is_empty() && ids.iter().all(|id| have.contains(id)) && no.is_none() {
            continue;
        }
        let ids: Vec<&str> = ids_all
            .iter()
            .filter(|id| ids.iter().any(|x| x == *id) && !have.iter().any(|x| x == *id))
            .copied()
            .collect();
        if let (Some(why), true) = (no, ids.is_empty()) {
            steps.push(no_step(format!("l{i}"), line, why));
            continue;
        }
        // A line that only gives the page link is a setting, not a step.
        if ids.is_empty() && link_in(line).is_some() {
            continue;
        }
        if ids.is_empty() {
            if !rx!(r"^(this is|so|then|and|the next step is)\b.{0,12}$", "i").is_match(line) {
                steps.push(no_step(
                    format!("l{i}"),
                    line,
                    "We can't do this yet. Ask our team to build it.",
                ));
            }
            continue;
        }
        for id in ids {
            let Some(c) = step_of(id) else {
                continue;
            };
            have.push(id.to_owned());
            let no_link = id == "src.engagers" && url.is_none();
            let why = if no_link {
                s("Paste the page you want to watch")
            } else {
                note_why(&c)
            };
            let can = if no_link {
                json!("partly")
            } else {
                c["can"].clone()
            };
            steps.push(pstep(
                format!("l{i}-{id}"),
                Some(id),
                line,
                &can,
                why,
                false,
                Some(&c["agent"]),
            ));
        }
        if let Some(why) = no {
            steps.push(no_step(format!("l{i}-no"), line, why));
        }
    }
    add_needs(&mut steps, &mut have);
    let src = steps
        .iter()
        .find(|x| step_id(x).is_some_and(|id| id.starts_with("src.")));
    let last = steps
        .iter()
        .find(|x| step_id(x).is_some_and(|id| id.starts_with("todo.")))
        .or_else(|| {
            steps
                .iter()
                .rev()
                .find(|x| step_id(x).is_some_and(|id| !id.is_empty() && !id.starts_with("src.")))
        });
    let short = |id: &str| -> String {
        match id {
            "src.engagers" => url.as_deref().map_or_else(
                || "LinkedIn engagers".to_owned(),
                |u| format!("{} engagers", name_from_link(u)),
            ),
            "src.visitors" => "Website visitors".to_owned(),
            "src.jobChange" => "Champion job changes".to_owned(),
            "src.hiring" => "Hiring accounts".to_owned(),
            "todo.connect" | "todo.email" => "sales".to_owned(),
            "abm.add" => "ABM".to_owned(),
            "ads.air" => "ads".to_owned(),
            "tell.team" => "the team".to_owned(),
            "judge.icp" => "ICP fits".to_owned(),
            "find.email" => "emails".to_owned(),
            "find.company" => "companies".to_owned(),
            "split.internal" => "external people".to_owned(),
            _ => "undefined".to_owned(),
        }
    };
    let name = match src {
        Some(sx) => format!(
            "{}{}",
            short(step_id(sx).unwrap_or("")),
            last.map_or(String::new(), |l| format!(
                " → {}",
                short(step_id(l).unwrap_or(""))
            ))
        ),
        None => "New playbook".to_owned(),
    };
    obj(vec![
        ("steps", Some(json!(steps))),
        ("url", url.and_then(s)),
        ("name", s(name)),
    ])
}

/// Any goal's steps: the plays picked for it, the parts nothing covers (can't do yet, with why), then the daily
/// check. `picked`: `{ steps: [{ id, why? }], missing: [{ part, why }] }`.
pub fn custom_steps(g: &Value, picked: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for x in picked["steps"].as_array().into_iter().flatten() {
        let id = js::tpl(&x["id"]);
        let Some(st) = step_of(&id) else {
            continue;
        };
        let says = [&x["why"], &st["note"], &st["label"]]
            .into_iter()
            .find(|v| !v.is_null())
            .map_or_else(|| "undefined".to_owned(), js::tpl);
        let why = if st["can"] == "partly" && js::truthy(&st["note"]) {
            js::tpl(&st["note"]).split(" · ").last().map(|w| json!(w))
        } else {
            None
        };
        out.push(pstep(
            id.clone(),
            Some(&id),
            &says,
            &st["can"],
            why,
            false,
            Some(&st["agent"]),
        ));
    }
    for (i, m) in picked["missing"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        out.push(pstep(
            format!("m{i}"),
            None,
            &js::tpl(&m["part"]),
            &json!("no"),
            Some(m["why"].clone()).filter(|w| !w.is_null()),
            false,
            None,
        ));
    }
    if let Some(rv) = goal_steps("custom").first() {
        let says = g["what"]
            .as_str()
            .map_or_else(|| js::tpl(&rv["label"]), str::to_owned);
        out.push(pstep(
            js::tpl(&rv["id"]),
            rv["id"].as_str(),
            &says,
            &rv["can"],
            note_why(rv),
            false,
            Some(&rv["agent"]),
        ));
    }
    out
}

/// "https://www.linkedin.com/company/acme-legal/" → "Acme Legal".
pub fn name_from_link(url: &str) -> String {
    let u = url.strip_suffix('/').unwrap_or(url);
    let slug = u.rsplit('/').next().unwrap_or("");
    // decodeURIComponent: a malformed escape throws in the app; here it's left as typed.
    let decoded = percent_encoding::percent_decode_str(slug)
        .decode_utf8()
        .map_or_else(|_| slug.to_owned(), |x| x.into_owned());
    let base = rx!(r"-\d+$", "").replace(&decoded, "");
    let words: Vec<String> = rx!(r"[-_]+", "")
        .split(&base)
        .filter(|w| !w.is_empty())
        .map(cap_first)
        .collect();
    let out = words.join(" ");
    if out.is_empty() {
        "LinkedIn".to_owned()
    } else {
        out
    }
}

/// How many steps can run, partly run, or can't: `{ yes, partly, no }`.
pub fn counts(p: &Value) -> Value {
    let steps = p["steps"].as_array().map_or(&[][..], Vec::as_slice);
    let c = |k: &str| steps.iter().filter(|x| x["can"] == k).count();
    json!({ "yes": c("yes"), "partly": c("partly"), "no": c("no") })
}

/// Ways to start a people playbook (`EXAMPLES`): `[{ name, text }]`.
pub static EXAMPLES: LazyLock<Value> = LazyLock::new(|| {
    json!([
        { "name": "Competitor engagers → sales", "text": "1. Track this competitor's LinkedIn page daily to see who engages: https://www.linkedin.com/company/acme-legal/\n2. Scrape the likers and commenters.\n3. Identify which company they belong to.\n4. Split them into internal (the competitor's own staff) and external.\n5. Judge how much of an ICP fit the external folks are.\n6. Push the ICP fits to sales: send a connect request, identify the account and its buying committee, and run ads." },
        { "name": "Website visitors → sales", "text": "1. Companies visiting our website.\n2. Judge their ICP fit.\n3. Add the good fits to ABM with their buying committee and run air cover ads.\n4. Reps send a connect request and an email." },
        { "name": "Champions who moved", "text": "1. Past champions who changed jobs.\n2. Judge if the new company is an ICP fit.\n3. Find their work email and have the rep send an email." },
    ])
});

/// Every step a playbook can use (the "Add a step" list): people steps, goal steps, then plays (not set-up ones).
pub fn all_steps() -> Vec<Value> {
    let mut out: Vec<Value> = catalogue().to_vec();
    out.extend(all_goal_steps().into_iter().cloned());
    out.extend(
        PLAYS
            .iter()
            .filter(|p| {
                !rx!(
                    r"\.(setup|connect|metaconnect|gads|invite|pays|operators|autonomy|ask)$",
                    ""
                )
                .is_match(p["id"].as_str().unwrap_or(""))
            })
            .map(play_step),
    );
    out
}

/// The person's own step list: `keys` in the order they want (anything left out is removed), `add` new step ids at
/// the end, `words` a step in their words (`plays`: an any-goal playbook, words become plays). Steps a kept step
/// needs are added back in front of it. Err: the app's 400 when a removed step is needed by a kept one.
pub fn edit_steps(
    p: &Value,
    keys: &[String],
    add: Option<&[String]>,
    words: Option<&str>,
    plays: bool,
) -> Result<Value, String> {
    let empty = vec![];
    let old = p["steps"].as_array().unwrap_or(&empty);
    let has_url = js::truthy(&p["url"]);
    // (index in the old list, step): the app compares the last step by identity.
    let by_key = |k: &str| {
        old.iter()
            .enumerate()
            .rev()
            .find(|(_, x)| x["key"].as_str() == Some(k))
    };
    let mut out: Vec<(Option<usize>, Value)> = keys
        .iter()
        .filter_map(|k| by_key(k).map(|(i, x)| (Some(i), x.clone())))
        .collect();
    let mut have: Vec<String> = out
        .iter()
        .filter_map(|(_, x)| step_id(x).filter(|s| !s.is_empty()).map(str::to_owned))
        .collect();
    // Removing a step another kept step needs: say which, rather than quietly putting it back.
    for gone in old.iter().filter_map(step_id) {
        if gone.is_empty() || have.iter().any(|h| h == gone) {
            continue;
        }
        let user = out.iter().find(|(_, x)| {
            needs_of(step_id(x).unwrap_or(""))
                .iter()
                .any(|nd| nd == gone)
        });
        if let Some((_, u)) = user {
            let label =
                step_of(step_id(u).unwrap_or("")).map_or(String::new(), |c| js::tpl(&c["label"]));
            return Err(format!("“{label}” needs this step: remove that one first"));
        }
    }
    for id in add.unwrap_or(&[]) {
        let Some(c) = step_of(id) else {
            continue;
        };
        if have.contains(id) {
            continue;
        }
        have.push(id.clone());
        let eng_no_link = id == "src.engagers" && !has_url;
        let why = if eng_no_link {
            s("Paste the page you want to watch")
        } else {
            note_why(&c)
        };
        let can = if eng_no_link {
            json!("partly")
        } else {
            c["can"].clone()
        };
        let key = format!("u-{id}-{}", out.len());
        let step = pstep(
            key,
            c["id"].as_str(),
            "(you added this)",
            &can,
            why,
            false,
            Some(&c["agent"]),
        );
        out.push((None, step));
    }
    let words = words.map(js::trim).filter(|w| !w.is_empty());
    if let Some(w) = words {
        let new: Vec<Value> = if plays {
            let g = json!({ "kind": "custom", "target": 1, "unit": "done", "channels": [] });
            let mut st = custom_steps(&g, &pick_plays(w));
            st.pop();
            st
        } else {
            // The words' reading doesn't depend on the clock unless they name a goal, and then nothing is added.
            let r = read_playbook(w, None, DateTime::UNIX_EPOCH, None);
            if r.get("goal").is_some() {
                vec![]
            } else {
                r["steps"].as_array().cloned().unwrap_or_default()
            }
        };
        for x in new {
            let sid = step_id(&x).filter(|s| !s.is_empty()).map(str::to_owned);
            if let Some(sid) = &sid {
                if have.contains(sid) {
                    continue;
                }
                have.push(sid.clone());
            }
            let mut y = x.clone();
            y["key"] = json!(format!("w-{}-{}", out.len(), js::tpl(&x["key"])));
            out.push((None, y));
        }
    }
    let mut k = 0;
    while k < out.len() {
        let id = step_id(&out[k].1).unwrap_or("").to_owned();
        let need: Vec<String> = needs_of(&id)
            .into_iter()
            .filter(|x| !have.contains(x))
            .collect();
        for nd in need {
            let Some(c) = step_of(&nd) else {
                continue;
            };
            have.push(nd.clone());
            let user = step_of(&id).map_or(String::new(), |u| js::tpl(&u["label"]).to_lowercase());
            out.insert(
                k,
                (
                    None,
                    pstep(
                        format!("add-{nd}"),
                        Some(&nd),
                        &format!("(added for you: {user} needs it)"),
                        &c["can"],
                        note_why(&c),
                        true,
                        Some(&c["agent"]),
                    ),
                ),
            );
            k += 1;
        }
        k += 1;
    }
    // Added steps go before a goal's check, which stays last unless it was moved on purpose.
    let added = add.is_some_and(|a| !a.is_empty()) || words.is_some();
    if let Some(li) = old.len().checked_sub(1) {
        let review = step_id(&old[li]).is_some_and(|s| s.starts_with("g.review."));
        if added
            && review
            && let Some(pos) = out.iter().position(|(i, _)| *i == Some(li))
        {
            let x = out.remove(pos);
            out.push(x);
        }
    }
    Ok(json!(out.into_iter().map(|(_, x)| x).collect::<Vec<_>>()))
}

/// What a line typed in a playbook's change box asks for: `{ kind: "start" | "pause" | "test" }`,
/// `{ kind: "remove", index }`, `{ kind: "move", index, by }`, `{ kind: "replace", index, words }`,
/// `{ kind: "ask", say }` or `{ kind: "words" }`. `steps`: how many steps the playbook has.
pub fn read_command(text: &str, steps: usize) -> Value {
    let low = js::trim(text).to_lowercase();
    let t = rx!(r"[.!]+$", "").replace(&low, "");
    if rx!(
        r"^(please\s+)?(start|turn (it )?on|switch (it )?on|run|launch|go live|kick (it )?off|activate|begin)\b(\s+(it|the playbook|this|now))*$",
        ""
    )
    .is_match(&t)
    {
        return json!({ "kind": "start" });
    }
    if rx!(
        r"^(please\s+)?(pause|stop|turn (it )?off|switch (it )?off|deactivate|hold)\b(\s+(it|the playbook|this|now))*$",
        ""
    )
    .is_match(&t)
    {
        return json!({ "kind": "pause" });
    }
    if rx!(r"^(test|try)( it| the playbook)?( on 10( people)?)?$", "").is_match(&t) {
        return json!({ "kind": "test" });
    }
    let Some(m) = rx!(r"\bstep\s+(\d+)\b", "").captures(&t) else {
        return json!({ "kind": "words" });
    };
    let said = m[1].to_owned();
    let i = js::to_number(&json!(said)) - 1.;
    if i < 0. || i >= steps as f64 {
        return json!({ "kind": "ask", "say": format!("There's no step {said}: this playbook has {steps} steps.") });
    }
    let index = js::jnum(i);
    if rx!(r"^(remove|delete|drop|skip|take out)\b", "").is_match(&t) {
        return json!({ "kind": "remove", "index": index });
    }
    if rx!(r"^move\b", "").is_match(&t) && rx!(r"\b(up|earlier|first)\b", "").is_match(&t) {
        return json!({ "kind": "move", "index": index, "by": -1 });
    }
    if rx!(r"^move\b", "").is_match(&t) && rx!(r"\b(down|later|last)\b", "").is_match(&t) {
        return json!({ "kind": "move", "index": index, "by": 1 });
    }
    if rx!(r"^(change|replace|edit|swap|make|update)\b", "").is_match(&t) {
        let w = rx!(
            r"\bstep\s+\d+\s*(?:to|into|with|so (?:it|that)|:|-)\s*(.+)$",
            "i"
        )
        .captures(js::trim(text))
        .and_then(|c| c.get(1))
        .map(|x| js::trim(x.as_str()).to_owned());
        let n1 = js::num_str(i + 1.);
        return match w {
            Some(w) if super::len16(&w) >= 4 => {
                json!({ "kind": "replace", "index": index, "words": w })
            }
            _ => {
                json!({ "kind": "ask", "say": format!("What should step {n1} do instead? Say it like: change step {n1} to find personal emails too.") })
            }
        };
    }
    json!({ "kind": "words" })
}
