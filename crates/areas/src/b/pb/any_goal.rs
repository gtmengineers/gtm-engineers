//! Any goal (the app's `lib/any-goal.ts`): a goal no kind covers is planned from the plays the agents can run. The
//! company AI picks the plays ([`check_picked`] checks its answer); with AI off [`pick_plays`] picks them itself.
use super::{len16, obj, on_first_line, s};
use crate::toolkit::js;
use serde_json::{Value, json};
use std::sync::LazyLock;

/// The plays catalogue (`lib/plays-catalogue.json`): `{ plays, tools }`.
pub static CAT: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("plays-catalogue.json")).expect("plays-catalogue.json reads")
});
/// Every play and data tool: `{ id, agent, name, line, cost?, off? }`.
pub static PLAYS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    let list = |k: &str| CAT[k].as_array().cloned().unwrap_or_default();
    let mut v = list("plays");
    v.extend(list("tools"));
    v
});

/// The play with this id.
pub fn play_of(id: &str) -> Option<&'static Value> {
    PLAYS.iter().find(|p| p["id"].as_str() == Some(id))
}

/// Each agent's name on screen (`AGENT_NAMES`).
pub const AGENT_NAMES: [(&str, &str); 9] = [
    ("chief", "Chief of staff"),
    ("search", "Search & AI answers"),
    ("abm", "ABM"),
    ("outbound", "Outbound"),
    ("linkedin", "LinkedIn"),
    ("newsletter", "Newsletter"),
    ("creatives", "Creatives"),
    ("pr", "PR & Media"),
    ("ads", "Ads"),
];
/// `AGENT_NAMES[agent]`.
pub fn agent_name(agent: &str) -> Option<&'static str> {
    AGENT_NAMES
        .iter()
        .find(|(k, _)| *k == agent)
        .map(|(_, v)| *v)
}

/// A play as a playbook step: a play of an agent that isn't set up yet is only partly possible.
pub fn play_step(p: &Value) -> Value {
    let off = js::truthy(&p["off"]);
    let line = js::tpl(&p["line"]);
    let cost = p["cost"]
        .as_str()
        .filter(|c| !c.is_empty() && *c != "Included");
    let note = if off {
        format!(
            "{line} · {} isn't set up yet",
            agent_name(p["agent"].as_str().unwrap_or("")).unwrap_or("undefined")
        )
    } else {
        line
    };
    obj(vec![
        ("id", Some(p["id"].clone())),
        ("agent", Some(p["agent"].clone())),
        ("label", Some(p["name"].clone())),
        ("often", s("When the plan calls for it")),
        ("cost", cost.and_then(s)),
        ("can", s(if off { "partly" } else { "yes" })),
        ("note", s(note)),
    ])
}

/// How a topic is matched: a plain search, or "not this, then that" on the first line (the app's `^(?!.*a).*b`).
enum Topic {
    Re(&'static str),
    NotThen(&'static str, &'static str),
}
const PODCAST_OWN: &str = r"\b(?:launch|start|publish|record|host|run|grow)\w*\s+(?:a\s+|an\s+|our\s+|my\s+)?(?:own\s+|new\s+|customer\s+|company\s+|weekly\s+|monthly\s+)*podcast";
/// Words in a goal → the plays that move it, in the order they'd run.
const TOPICS: [(Topic, &[&str]); 22] = [
    (
        Topic::Re(PODCAST_OWN),
        &[
            "creatives.short",
            "search.repurpose",
            "linkedin.post",
            "newsletter.plan",
        ],
    ),
    (
        Topic::NotThen(PODCAST_OWN, r"\bpodcasts?\b"),
        &["pr.podcasts", "pr.pitch"],
    ),
    (
        Topic::Re(r"\b(press|coverage|journalists?|media|featured|news|techcrunch|forbes)\b"),
        &[
            "pr.ideas",
            "pr.journalists",
            "pr.pitch",
            "pr.requests",
            "pr.coverage",
        ],
    ),
    (
        Topic::Re(r"\b(best[- ]of|top \d+ lists?|listicles?|round-?ups?)\b"),
        &["pr.lists"],
    ),
    (
        Topic::Re(r"\b(reviews?|g2|capterra|trustpilot|ratings?)\b"),
        &["pr.reviews"],
    ),
    (
        Topic::Re(r"\bguest[- ]posts?\b"),
        &["pr.guest", "pr.write-guest"],
    ),
    (
        Topic::Re(r"\b(webinars?|live session|workshop)\b"),
        &[
            "linkedin.post",
            "newsletter.plan",
            "outbound.campaign",
            "creatives.webinar",
        ],
    ),
    (
        Topic::Re(r"\b(events?|conference|summit|meetup|trade ?show)\b"),
        &["outbound.find", "outbound.campaign", "linkedin.post"],
    ),
    (
        Topic::Re(r"\b(newsletter|subscribers?|email list)\b"),
        &["newsletter.plan", "linkedin.post", "newsletter.subscribers"],
    ),
    (
        Topic::Re(r"\b(traffic|visitors|seo|organic|rank(ing)?s?|google search|page one)\b"),
        &[
            "search.keywords",
            "search.article",
            "search.refresh",
            "search.rankings",
        ],
    ),
    (
        Topic::Re(r"\b(ai answers?|chatgpt|perplexity|llms?|ai search|cited)\b"),
        &["search.ai", "search.article"],
    ),
    (
        Topic::Re(r"\b(sign-?ups?|trials?|demo requests?|leads?|inbound|mqls?)\b"),
        &[
            "search.keywords",
            "search.article",
            "ads.keywords",
            "ads.create",
            "outbound.campaign",
        ],
    ),
    (
        Topic::Re(
            r"\b(new market|country|countries|region|germany|france|uk|europe|emea|apac|latam|japan|india|expand\w*|international)\b",
        ),
        &[
            "abm.icp",
            "outbound.plan",
            "outbound.find",
            "outbound.campaign",
            "ads.keywords",
        ],
    ),
    (
        Topic::NotThen(
            r"\b(?:in|into) (?:a new|new|the)?\s*(?:market|country|region|germany|france|uk|europe|emea|apac|latam|japan|india)\b",
            r"\b(launch(es|ing)?|product hunt|release|new feature|go live)\b",
        ),
        &[
            "linkedin.release",
            "pr.journalists",
            "pr.pitch",
            "newsletter.plan",
            "creatives.short",
        ],
    ),
    (
        Topic::Re(r"\b(target accounts?|enterprise|abm|logos?|fortune \d+)\b"),
        &[
            "abm.accounts",
            "abm.plan",
            "abm.group",
            "abm.ads",
            "abm.emails",
        ],
    ),
    (
        Topic::Re(r"\b(brand|awareness|known|thought leader\w*|mindshare)\b"),
        &[
            "linkedin.plan",
            "linkedin.post",
            "creatives.ads",
            "ads.meta",
        ],
    ),
    (
        Topic::Re(r"\b(videos?|youtube|reels?|shorts)\b"),
        &["creatives.short", "creatives.presenter"],
    ),
    (
        Topic::Re(
            r"\b(partners?|partnerships?|resellers?|agencies|integrations? partners?|affiliates?)\b",
        ),
        &["outbound.find", "outbound.campaign", "outbound.replies"],
    ),
    (
        Topic::Re(r"\b(case stud(y|ies)|testimonials?|customer stories)\b"),
        &["pr.reviews", "linkedin.post"],
    ),
    (
        Topic::Re(r"\b(churn|retention|renewals?|upsell|expansion revenue)\b"),
        &["abm.accounts", "abm.emails", "abm.handoff"],
    ),
    (
        Topic::Re(r"\b(ads?|paid|ppc|cost per)\b"),
        &["ads.keywords", "ads.ads", "ads.create", "ads.campaigns"],
    ),
    (
        Topic::Re(r"\blinkedin\b"),
        &["linkedin.plan", "linkedin.post", "linkedin.comment"],
    ),
];

/// Parts people ask for that no agent does, with why: shown as steps we can't do yet.
const CANT: [(&str, &str, &str); 6] = [
    (
        r"\b(cold )?call(s|ing)?\b|\bphone\b",
        "Calls",
        "Calls aren't part of the agents yet",
    ),
    (
        r"\b(booth|swag|print(ed)?|merch|billboards?|direct mail)\b",
        "Physical things (booths, print, swag)",
        "The agents don't order or ship physical things yet",
    ),
    (
        r"\b(translat\w*|locali[sz]\w*|in german|in french|in spanish|in japanese)\b",
        "Translating your site and copy",
        "No agent translates yet: your AI can draft, a native speaker should check",
    ),
    (
        r"\b(hire|hiring|recruit\w*|headcount)\b",
        "Hiring people",
        "Hiring isn't something the agents do",
    ),
    (
        r"\b(pricing page|change (our )?pric\w*|discount\w*)\b",
        "Changing your prices",
        "Pricing is your call; the agents can test the page copy",
    ),
    // Our own show: the plays promote each episode; nobody records, edits the audio or lists it in podcast apps.
    (
        r"\b(?:launch|start|publish|record|host|run)\w*\s+(?:a\s+|an\s+|our\s+|my\s+)?(?:own\s+|new\s+|customer\s+|company\s+|weekly\s+|monthly\s+)*podcast",
        "Recording and publishing the episodes",
        "No agent records, edits audio or lists a show in podcast apps yet; they promote each episode",
    ),
];

static TOPIC_RES: LazyLock<Vec<(Option<regex::Regex>, Option<regex::Regex>)>> =
    LazyLock::new(|| {
        TOPICS
            .iter()
            .map(|(t, _)| match t {
                Topic::Re(p) => (Some(crate::search::jre(p, "i")), None),
                Topic::NotThen(no, yes) => (
                    Some(crate::search::jre(yes, "i")),
                    Some(crate::search::jre(no, "i")),
                ),
            })
            .collect()
    });
static CANT_RES: LazyLock<Vec<regex::Regex>> = LazyLock::new(|| {
    CANT.iter()
        .map(|(p, _, _)| crate::search::jre(p, "i"))
        .collect()
});

/// Does topic `i` match the goal.
fn topic_hits(i: usize, goal: &str) -> bool {
    match &TOPIC_RES[i] {
        (Some(re), None) => re.is_match(goal),
        // `^(?!.*no).*yes`: neither may start past the first line.
        (Some(yes), Some(no)) => !on_first_line(no, goal) && on_first_line(yes, goal),
        _ => false,
    }
}
/// The parts nothing covers, for this goal: `(part, why)`.
fn cant_of(goal: &str) -> Vec<(&'static str, &'static str)> {
    CANT.iter()
        .zip(CANT_RES.iter())
        .filter(|(_, re)| re.is_match(goal))
        .map(|((_, part, why), _)| (*part, *why))
        .collect()
}

const STOP: &str = "that this with from your their more have into than then they them what when where which will would about over just like some 2026 2027 goal want need make help find more get";
/// A goal's words, lower case, without stop words and endings.
fn words(s: &str) -> Vec<String> {
    let low = s.to_lowercase();
    rx!(r"[a-z][a-z-]{3,}", "")
        .find_iter(&low)
        .map(|m| m.as_str())
        .filter(|w| !STOP.split(' ').any(|x| x == *w))
        .map(|w| rx!(r"(ing|es|s|ed)$", "").replace(w, "").into_owned())
        .collect()
}

/// Set-up and money plays: never a step of a goal.
fn setup_play(id: &str) -> bool {
    rx!(
        r"^chief\.|\.(setup|connect|metaconnect|gads|invite|pays|operators|autonomy|ask|ask-play)$",
        ""
    )
    .is_match(id)
}

/// The plays for a goal without AI: topic words first, then the plays whose names share words with the goal.
/// Returns `{ steps: [{ id }], missing: [{ part, why }] }`.
pub fn pick_plays(goal: &str) -> Value {
    let mut ids: Vec<String> = vec![];
    for (i, (_, ps)) in TOPICS.iter().enumerate() {
        if topic_hits(i, goal) {
            for p in *ps {
                if !ids.iter().any(|x| x == p) && play_of(p).is_some() {
                    ids.push((*p).to_owned());
                }
            }
        }
    }
    if ids.is_empty() {
        let w = words(goal);
        let mut scored: Vec<(&Value, usize)> = PLAYS
            .iter()
            .filter(|p| {
                let id = p["id"].as_str().unwrap_or("");
                !rx!(
                    r"^chief\.|\.(setup|connect|invite|pays|operators|autonomy|ask)$",
                    ""
                )
                .is_match(id)
            })
            .map(|p| {
                let text = format!("{} {}", js::tpl(&p["name"]), js::tpl(&p["line"]));
                (p, words(&text).iter().filter(|x| w.contains(x)).count())
            })
            .filter(|(_, n)| *n > 0)
            .collect();
        scored.sort_by_key(|a| std::cmp::Reverse(a.1));
        for (p, _) in scored.iter().take(3) {
            ids.push(p["id"].as_str().unwrap_or("").to_owned());
        }
    }
    let mut missing: Vec<Value> = cant_of(goal)
        .into_iter()
        .map(|(part, why)| json!({ "part": part, "why": why }))
        .collect();
    if ids.is_empty() && missing.is_empty() {
        let head = goal.split(['.', '\n']).next().unwrap_or("");
        missing
            .push(json!({ "part": js::slice(js::trim(head), 80), "why": "No play does this yet" }));
    }
    let steps: Vec<Value> = ids.iter().take(7).map(|id| json!({ "id": id })).collect();
    json!({ "steps": steps, "missing": missing })
}

/// The company AI's answer, checked: only plays that exist, at most 8, missing parts kept. Falls back to
/// [`pick_plays`]. `ai` is the answer as the app receives it: a string (its JSON is found in the text) or a parsed value.
pub fn check_picked(goal: &str, ai: Option<&Value>) -> Value {
    let j: Value = match ai {
        Some(Value::String(t)) => last_json(t).unwrap_or(Value::Null),
        Some(v) => v.clone(),
        None => Value::Null,
    };
    let mut uniq: Vec<Value> = vec![];
    for st in j["steps"].as_array().into_iter().flatten() {
        let Some(id) = st["id"].as_str() else {
            continue;
        };
        if !js::truthy(st) || play_of(id).is_none() || setup_play(id) {
            continue;
        }
        if uniq.iter().any(|u| u["id"].as_str() == Some(id)) {
            continue;
        }
        let why = st["why"].as_str().map(|w| js::slice(w, 160));
        uniq.push(obj(vec![("id", s(id)), ("why", why.and_then(s))]));
    }
    uniq.truncate(8);
    // Tracking the number is the goal's own daily check, not a gap.
    let tracking = rx!(
        r"\b(track|count|measur|report)\w*\b[^.]{0,40}\b(goal|target|progress|bookings|number)",
        "i"
    );
    let mut missing: Vec<Value> = j["missing"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| {
            js::truthy(m)
                && m["part"].is_string()
                && !tracking.is_match(&format!(
                    "{} {}",
                    js::tpl(&m["part"]),
                    if m["why"].is_null() {
                        String::new()
                    } else {
                        js::string(&m["why"])
                    }
                ))
        })
        .map(|m| {
            let why = if m["why"].is_null() {
                "No play does this yet".to_owned()
            } else {
                js::string(&m["why"])
            };
            json!({ "part": js::slice(&js::tpl(&m["part"]), 80), "why": short(&why) })
        })
        .take(4)
        .collect();
    // Parts we know no play covers stay, whatever the AI said.
    for (part, why) in cant_of(goal) {
        if !missing.iter().any(|m| m["part"].as_str() == Some(part)) {
            missing.push(json!({ "part": part, "why": why }));
        }
    }
    if uniq.is_empty() && missing.is_empty() {
        return pick_plays(goal);
    }
    json!({ "steps": uniq, "missing": missing })
}

/// The last JSON object in an AI's answer that reads and has `steps` or `missing`.
pub fn last_json(text: &str) -> Option<Value> {
    let mut starts: Vec<usize> = vec![];
    let mut depth = 0usize;
    let mut found: Vec<&str> = vec![];
    for (i, c) in text.char_indices() {
        if c == '{' {
            if depth == 0 {
                starts.push(i);
            }
            depth += 1;
        } else if c == '}' && depth > 0 {
            depth -= 1;
            if depth == 0
                && let Some(st) = starts.last()
            {
                found.push(&text[*st..=i]);
            }
        }
    }
    found.iter().rev().find_map(|f| {
        serde_json::from_str::<Value>(f)
            .ok()
            .filter(|j| j.get("steps").is_some() || j.get("missing").is_some())
    })
}

/// What the company AI is asked (the answer goes through [`check_picked`]).
pub fn pick_prompt() -> String {
    let list: Vec<String> = PLAYS
        .iter()
        .map(|p| {
            format!(
                "{}: {} ({})",
                js::tpl(&p["id"]),
                js::tpl(&p["name"]),
                js::tpl(&p["line"])
            )
        })
        .collect();
    format!(
        "You plan a B2B company's goal from the plays its agents can run. Use only these ids, in the order they'd run, at most 8; skip set-up and chief.* plays (a daily check against the goal's number is added for you). A part of the goal no play covers goes in \"missing\" with why, in one short plain sentence. Answer with the JSON only.\n{}\nAnswer JSON {{\"steps\":[{{\"id\":\"…\",\"why\":\"how it moves the goal, one short line\"}}],\"missing\":[{{\"part\":\"…\",\"why\":\"…\"}}]}}.",
        list.join("\n")
    )
}

/// One sentence, at most 140 characters.
fn short(text: &str) -> String {
    // `s.split(/(?<=[.!?])\s/)[0]`: up to the first space that follows . ! or ?.
    let mut cut = text.len();
    let mut prev: Option<char> = None;
    for (i, c) in text.char_indices() {
        if js::is_ws(c) && matches!(prev, Some('.' | '!' | '?')) {
            cut = i;
            break;
        }
        prev = Some(c);
    }
    let one = js::trim(&text[..cut]);
    if len16(one) > 140 {
        let head = js::slice(one, 138);
        format!("{}…", rx!(r"\s+\S*$", "").replace(&head, ""))
    } else {
        one.to_owned()
    }
}
