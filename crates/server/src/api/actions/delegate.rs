//! Chief hands an ask to an agent through that agent's own actions (the app's `pipeline/b/delegate.ts`): the same
//! actions and role checks a person's click uses. Free-typed words always go to the agent's AI with its tools (the
//! owner's rule): only a slash command ("/track \"clm tool\"", "/check the competitors") is read here and mapped
//! to an action, as an exact shortcut. Used by chief.delegate, Slack commands and playbook triggers.
use super::{AR, Cx, bad, g, sv};
use gtm_areas::b::Role;
use gtm_areas::b::records;
use gtm_areas::toolkit::js;
use regex::{Regex, RegexBuilder};
use serde_json::{Value, json};
use std::sync::LazyLock;

/// Where an ask goes: one of the agent's actions, a direct answer, or nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum Routed {
    Action {
        action: String,
        body: Value,
        did: String,
    },
    Answer(String),
}

fn re(p: &str) -> Regex {
    Regex::new(p).expect("pattern")
}
fn rei(p: &str) -> Regex {
    RegexBuilder::new(p)
        .case_insensitive(true)
        .build()
        .expect("pattern")
}

const ADD_SRC: &str = r"^(?:please\s+|can you\s+|could you\s+|i want to\s+|let'?s\s+)?(?:add|track|start tracking|follow|watch|include)\b";
const REMOVE_SRC: &str = r"\b(?:remove|untrack|stop tracking|stop watching|stop checking|delete|drop|unfollow|get rid of)\b";
static ADD: LazyLock<Regex> = LazyLock::new(|| re(ADD_SRC));
static REMOVE: LazyLock<Regex> = LazyLock::new(|| re(REMOVE_SRC));
static READ: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"^(?:what|which|who|show|list|see|tell me|give me|how many)\b|\b(?:am i|are we) (?:tracking|watching|checking)\b",
    )
});
static DOMAIN: LazyLock<Regex> = LazyLock::new(|| re(r"\b((?:[a-z0-9-]+\.)+[a-z]{2,})\b"));
static QUOTED: LazyLock<Regex> = LazyLock::new(|| re(r#"["“”]([^"“”]+)["“”]"#));

fn uniq(xs: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for x in xs {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// The items named in an ask: quoted ones if any, else the words after the noun (or the verb), split on commas and
/// "and".
pub fn items_in(ask: &str, noun: &str) -> Vec<String> {
    let quoted: Vec<String> = QUOTED
        .captures_iter(ask)
        .map(|c| c[1].trim().to_owned())
        .filter(|x| !x.is_empty())
        .collect();
    if !quoted.is_empty() {
        return uniq(quoted);
    }
    static Q_END: LazyLock<Regex> = LazyLock::new(|| re(r"\?+$"));
    let low = Q_END.replace(ask, "").trim().to_owned();
    let by_noun = rei(&format!(r"(?:{noun})\s*:?\s*(.+)$"));
    let by_verb = rei(&format!(r"(?:{}|{REMOVE_SRC})\s*:?\s*(.+)$", &ADD_SRC[1..]));
    let m = by_noun.captures(&low).or_else(|| by_verb.captures(&low));
    let rest = m
        .and_then(|c| c.get(c.len() - 1).map(|x| x.as_str().to_owned()))
        .unwrap_or_default();
    static TAIL1: LazyLock<Regex> = LazyLock::new(|| {
        rei(
            r"\s+(?:to|from|in|on)\s+(?:my|our|the)\s+(?:list|tracking|tracked keywords|prompts|competitors)\b.*$",
        )
    });
    static TAIL2: LazyLock<Regex> = LazyLock::new(|| rei(r"\s+(?:please|for me|thanks?)\.?$"));
    static SPLIT: LazyLock<Regex> = LazyLock::new(|| rei(r"\s*(?:,|;|\n|\band\b)\s*"));
    static ART: LazyLock<Regex> = LazyLock::new(|| rei(r"^(?:the|a|an|these|this|those)\s+"));
    let rest = TAIL1.replace(&rest, "").into_owned();
    let rest = TAIL2.replace(&rest, "").into_owned();
    uniq(
        SPLIT
            .split(&rest)
            .map(|x| ART.replace(x, "").trim().to_owned())
            .filter(|x| super::len16(x) > 1 && super::len16(x) <= 120),
    )
}

fn listed(xs: &[String], n: usize) -> String {
    if xs.is_empty() {
        return "none yet".into();
    }
    let head = xs.iter().take(n).cloned().collect::<Vec<_>>().join(", ");
    if xs.len() > n {
        format!("{head}, and {} more", xs.len() - n)
    } else {
        head
    }
}
fn plural(n: usize, one: &str) -> String {
    format!(
        "{n} {}",
        if n == 1 {
            one.to_owned()
        } else {
            format!("{one}s")
        }
    )
}

/// The competitor list as Company profile and the Competitors page show it: the Search workspace's list (switched on),
/// named from Company profile's copy; a company without that list keeps its own copy.
pub(super) async fn competitors_of(
    db: &gtm_db::PgPool,
    company: &str,
) -> Result<Vec<(String, String)>, sqlx::Error> {
    static SCHEME: LazyLock<Regex> = LazyLock::new(|| re(r"^https?://(www\.)?"));
    static PATH: LazyLock<Regex> = LazyLock::new(|| re(r"/.*$"));
    let host = |d: &Value| {
        let s = match d {
            Value::Null => String::new(),
            Value::String(s) => s.clone(),
            v => js::string(v),
        };
        PATH.replace(&SCHEME.replace(&s, ""), "").to_lowercase()
    };
    let saved: Vec<(String, String)> = records::of_kind(db, company, "frame.COMPETITORS")
        .await?
        .into_iter()
        .map(|r| (sv(g(&r.doc, "name")), sv(g(&r.doc, "domain"))))
        .collect();
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'search'",
    )
    .bind(company)
    .fetch_optional(db)
    .await?;
    let list = doc
        .as_ref()
        .and_then(|d| d["competitors"].as_array())
        .filter(|l| !l.is_empty());
    let Some(list) = list else { return Ok(saved) };
    Ok(list
        .iter()
        .filter(|x| js::truthy(&x["domain"]) && x["on"] != Value::Bool(false))
        .map(|x| {
            let d = host(&x["domain"]);
            let name = saved
                .iter()
                .find(|s| s.1 == d)
                .map_or_else(|| d.clone(), |s| s.0.clone());
            (name, d)
        })
        .collect())
}

fn action(action: &str, body: Value, did: String) -> Option<Routed> {
    Some(Routed::Action {
        action: action.into(),
        body,
        did,
    })
}

fn list_route<'a>(
    db: &'a gtm_db::PgPool,
    company: &'a str,
    ask: &'a str,
) -> std::pin::Pin<
    Box<dyn std::future::Future<Output = Result<Option<Routed>, sqlx::Error>> + Send + 'a>,
> {
    Box::pin(async move {
        let a = ask.to_lowercase().trim().to_owned();
        let is_kw = re(r"\bkeywords?\b|\bsearch terms?\b").is_match(&a);
        let is_prompt = re(r"\bprompts?\b|\bai questions?\b").is_match(&a);
        let is_comp = re(r"\bcompetitors?\b|\brivals?\b").is_match(&a);
        let how = re(r"^(?:can|could|may|how (?:do|can|would|should)) (?:i|we)\b").is_match(&a)
            && !re(r#"["“”]"#).is_match(ask);
        if how && (is_kw || is_prompt || is_comp) {
            let noun = if is_comp {
                "competitor"
            } else if is_prompt {
                "prompt"
            } else {
                "keyword"
            };
            let after = re(r"^.*?(?:i|we)\s+").replace(&a, "").into_owned();
            if re(r"\b(?:read|see|view|look at|check|find|get)\b").is_match(&a)
                && !REMOVE.is_match(&a)
                && !ADD.is_match(&after)
            {
                return list_route(db, company, &format!("show my {noun}s")).await;
            }
            let eg = match noun {
                "keyword" => [
                    r#"track "contract software", "clm tool""#,
                    r#"stop tracking "clm tool""#,
                ],
                "prompt" => [
                    r#"add the prompt "best contract software for startups""#,
                    r#"remove the prompt "best contract software for startups""#,
                ],
                _ => [
                    "add acme.com as a competitor",
                    "remove acme.com from competitors",
                ],
            };
            let place = match noun {
                "keyword" => {
                    "Search › Tracked keywords: Add… to paste many, select rows and Archive to remove (Undo puts them back)"
                }
                "prompt" => {
                    "Search › AI prompts: Add… to paste many, select rows and Archive to remove"
                }
                _ => "Company profile › Competitors",
            };
            let verb = match noun {
                "competitor" => "watching",
                "prompt" => "checking",
                _ => "tracking",
            };
            return Ok(Some(Routed::Answer(format!(
                "Yes. Tell me here, e.g. {} or {}, one or many at once. Or use {place}. Say \"what {noun}s am I {verb}?\" to see the list.",
                eg[0], eg[1]
            ))));
        }
        let remove = REMOVE.is_match(&a);
        let add = !remove && ADD.is_match(&a);
        let read = !add && !remove && READ.is_match(&a);
        if is_comp && (add || remove || read) {
            let have = competitors_of(db, company).await?;
            if read {
                let ds: Vec<String> = have.iter().map(|c| c.1.clone()).collect();
                return Ok(Some(Routed::Answer(format!(
                    "Your competitors ({}): {}.",
                    have.len(),
                    listed(&ds, 15)
                ))));
            }
            let named = uniq(
                DOMAIN
                    .captures_iter(&a)
                    .map(|c| c[1].strip_prefix("www.").unwrap_or(&c[1]).to_owned()),
            );
            if named.is_empty() {
                return Ok(Some(Routed::Answer(
                    "Say which site, e.g. \"add acme.com as a competitor\".".into(),
                )));
            }
            let next: Vec<Value> = if remove {
                have.iter()
                    .filter(|c| !named.contains(&c.1))
                    .map(|c| json!({ "name": c.0, "domain": c.1 }))
                    .collect()
            } else {
                have.iter()
                    .map(|c| json!({ "name": c.0, "domain": c.1 }))
                    .chain(
                        named
                            .iter()
                            .filter(|d| !have.iter().any(|c| &c.1 == *d))
                            .map(|d| json!({ "name": d, "domain": d })),
                    )
                    .collect()
            };
            let changed = next.len().abs_diff(have.len());
            if changed == 0 {
                let one = named.len() == 1;
                return Ok(Some(Routed::Answer(if remove {
                    format!(
                        "{} {} on your competitor list.",
                        listed(&named, 15),
                        if one { "isn't" } else { "aren't" }
                    )
                } else {
                    format!(
                        "{} {} already on your competitor list.",
                        listed(&named, 15),
                        if one { "is" } else { "are" }
                    )
                })));
            }
            return Ok(action(
                "frame.saveCompetitors",
                json!({ "competitors": next }),
                if remove {
                    format!("Removed {} from your competitors", listed(&named, 15))
                } else {
                    format!(
                        "Added {} to your competitors (Company profile and the Competitors page)",
                        listed(&named, 15)
                    )
                },
            ));
        }
        let quote = |xs: &[String]| xs.iter().map(|x| format!("“{x}”")).collect::<Vec<_>>();
        if is_prompt && (add || remove || read) {
            let have: Vec<String> = records::of_kind(db, company, "prompt")
                .await?
                .iter()
                .map(|r| sv(g(&r.doc, "p")))
                .collect();
            if read {
                return Ok(Some(Routed::Answer(format!(
                    "You're checking {} in AI answers every Monday: {}.",
                    plural(have.len(), "prompt"),
                    listed(&have, 8)
                ))));
            }
            let items = items_in(ask, r"\bprompts?\b");
            if items.is_empty() {
                return Ok(Some(Routed::Answer(
                    "Say which prompt in quotes, e.g. add the prompt \"best contract software for startups\".".into(),
                )));
            }
            return Ok(if remove {
                action(
                    "search.removePrompts",
                    json!({ "prompts": items }),
                    format!("Stopped checking {}", listed(&quote(&items), 15)),
                )
            } else {
                action(
                    "search.addPrompts",
                    json!({ "prompts": items }),
                    format!(
                        "Added {} to AI prompts ($0.03 a prompt a week, checked Mondays)",
                        listed(&quote(&items), 15)
                    ),
                )
            });
        }
        if (is_kw || re(r"^stop tracking\b|^untrack\b").is_match(&a)) && (add || remove || read) {
            let have: Vec<String> = records::of_kind(db, company, "tracked")
                .await?
                .iter()
                .map(|r| sv(g(&r.doc, "kw")))
                .collect();
            if read {
                return Ok(Some(Routed::Answer(format!(
                    "You're tracking {}: {}.",
                    plural(have.len(), "keyword"),
                    listed(&have, 15)
                ))));
            }
            let items = items_in(ask, r"\bkeywords?\b");
            if items.is_empty() {
                return Ok(Some(Routed::Answer(
                    "Say which keywords, e.g. track \"contract software\" and \"clm tool\".".into(),
                )));
            }
            if remove {
                let known: Vec<String> = have.iter().map(|k| k.to_lowercase()).collect();
                let (hit, miss): (Vec<String>, Vec<String>) = items
                    .into_iter()
                    .partition(|k| known.contains(&k.to_lowercase()));
                if hit.is_empty() {
                    return Ok(Some(Routed::Answer(format!(
                        "You aren't tracking {}.",
                        listed(&miss, 15)
                    ))));
                }
                let tail = if miss.is_empty() {
                    String::new()
                } else {
                    format!("; you weren't tracking {}", listed(&miss, 15))
                };
                return Ok(action(
                    "search.untrack",
                    json!({ "keywords": hit }),
                    format!(
                        "Stopped tracking {} (no longer checked or charged from Monday){tail}",
                        listed(&hit, 15)
                    ),
                ));
            }
            return Ok(action(
                "search.track",
                json!({ "keywords": items }),
                format!(
                    "Tracking {} ($0.01 a keyword a week, first check Monday)",
                    listed(&items, 15)
                ),
            ));
        }
        Ok(None)
    })
}

/// A slash command's words (after the "/") → one of the agent's actions, a direct answer, or nothing.
async fn route_words(
    db: &gtm_db::PgPool,
    company: &str,
    agent: &str,
    ask: &str,
) -> Result<Option<Routed>, sqlx::Error> {
    let a = ask.to_lowercase();
    if agent == "search" || agent == "chief" {
        if let Some(r) = list_route(db, company, ask).await? {
            return Ok(Some(r));
        }
        // Paid runs start only when asked to run them, not on a word.
        if re(
            r"\b(?:check|run|re-?read|read|refresh|update|look at|analy[sz]e)\b.*\bcompetitors?\b",
        )
        .is_match(&a)
        {
            return Ok(action(
                "search.readCompetitors",
                json!({}),
                "Reading the watched competitors".into(),
            ));
        }
        if re(r"\b(?:check|run|refresh|update)\b.*\b(?:rank|ranks|rankings|positions?)\b|\b(?:how|where) (?:do|are|am) (?:we|i) rank").is_match(&a) {
            return Ok(action("search.run", json!({ "job": "rankCheck" }), "Running the rank check".into()));
        }
        if re(r"ai answer|chatgpt|gemini|ai overview").is_match(&a) {
            return Ok(action(
                "search.run",
                json!({ "job": "aiAnswers" }),
                "Asking the AI engines your prompts".into(),
            ));
        }
        if re(r"search console|clicks|impressions").is_match(&a) {
            return Ok(action(
                "search.run",
                json!({ "job": "gscSync" }),
                "Reading Search Console".into(),
            ));
        }
        if let Some(kw) = re(r"keyword(?:s| ideas| research)? (?:for|on|about) (.+)$").captures(&a)
        {
            let seed = kw[1].trim().to_owned();
            return Ok(action(
                "search.run",
                json!({ "job": "keywordResearch", "seed": seed }),
                format!("Researching keywords for “{seed}”"),
            ));
        }
        if let Some(wr) = re(r"(?:write|draft)\s+(?:the\s+)?(.+)$").captures(&a) {
            let want = re(r#"["“”]"#).replace_all(&wr[1], "").trim().to_owned();
            use gtm_areas::b::search_act::article;
            let plans = super::articles::pages(db, company)
                .await
                .map_err(|_| sqlx::Error::Protocol("couldn't read the content plan".into()))?;
            let hit = plans.iter().find(|p| {
                article::title_of(p).to_lowercase().contains(&want)
                    || sv(g(p, "planTitle")).to_lowercase().contains(&want)
                    || sv(g(p, "keyword")).to_lowercase().contains(&want)
            });
            if let Some(hit) = hit {
                let id = sv(g(hit, "id"));
                let title = article::title_of(hit);
                return Ok(if article::stage(hit) == "Idea" {
                    action(
                        "search.write",
                        json!({ "id": id, "step": "plan" }),
                        format!("Planned “{title}” (it needs your yes before writing)"),
                    )
                } else {
                    action(
                        "search.write",
                        json!({ "id": id, "step": "write" }),
                        format!("Writing “{title}”: brief, then the draft for your review"),
                    )
                });
            }
        }
    }
    Ok(None)
}

/// A slash command ("/track \"clm tool\"", "/check the competitors") → one of the agent's actions, a direct answer, or
/// nothing. Anything else (free-typed words) is never routed: it is for the agent's AI, which has the same actions as
/// tools and asks before anything that sends or spends.
pub async fn command(
    db: &gtm_db::PgPool,
    company: &str,
    agent: &str,
    ask: &str,
) -> Result<Option<Routed>, sqlx::Error> {
    match slash(ask) {
        Some(cmd) => route_words(db, company, agent, cmd).await,
        None => Ok(None),
    }
}

/// The words of a slash command ("/check the competitors" → "check the competitors"); None for anything else (a path
/// like "/blog/x" in a sentence isn't one: the slash must start the text and a word must follow it).
pub fn slash(ask: &str) -> Option<&str> {
    let rest = ask.trim_start().strip_prefix('/')?;
    rest.chars()
        .next()
        .is_some_and(char::is_alphabetic)
        .then_some(rest.trim_end())
}

/// The role each routable action needs (the app's ACTIONS[name].need); all of them are an editor's.
pub fn routed_need(action: &str) -> Option<Role> {
    matches!(
        action,
        "frame.saveCompetitors"
            | "search.readCompetitors"
            | "search.track"
            | "search.untrack"
            | "search.addPrompts"
            | "search.removePrompts"
            | "search.run"
            | "search.write"
    )
    .then_some(Role::Editor)
}

/// Run an ask as the person who asked (their role checked as for a click): a slash command runs its action
/// (`{ ok, did, action?, jobId?, answer? }`); free-typed words go to the agent's AI in a chat (`{ ok, did, jobId,
/// chatId }`), exactly as if typed in that agent's chat.
pub async fn delegate(cx: &Cx<'_>, agent: &str, ask: &str) -> AR {
    if slash(ask).is_some() {
        let r = command(cx.db(), cx.co(), agent, ask).await?;
        return delegate_routed(cx, agent, r).await;
    }
    let agent = if gtm_areas::b::chief::AGENT_KEYS.contains(&agent) {
        agent
    } else {
        "chief"
    };
    let out = super::run(
        cx,
        "chief.ask",
        &json!({ "agent": agent, "ask": ask, "stored": true }),
    )
    .await?;
    let who = if agent == "chief" { "Chief" } else { agent };
    let mut r = json!({ "ok": true, "did": format!("{who} will answer in chat") });
    if let Some(j) = out.get("id").filter(|j| js::truthy(j)) {
        r["jobId"] = j.clone();
    }
    Ok(r)
}

/// The Chief hands one piece of work to an agent (a plan's step, a hand-off from chat, a scheduled task): chief.delegate's
/// role check (an editor's), then the words go to that agent's AI with its own tools, as a message in `chat` (the
/// agent's chat for this project). `key` makes it once: the same key again gets the first one's job.
pub async fn hand_to(cx: &Cx<'_>, agent: &str, ask: &str, chat: &str, key: &str) -> AR {
    let need = super::need("chief.delegate").unwrap_or(Role::Editor);
    if cx.s.role < need {
        return Err(bad("You can look but not change things here"));
    }
    if !gtm_areas::b::chief::AGENT_KEYS.contains(&agent) {
        return Err(bad("No such agent"));
    }
    let out = super::run(
        cx,
        "chief.ask",
        &json!({ "agent": agent, "ask": ask, "chatId": chat, "clientKey": key, "stored": true }),
    )
    .await?;
    let job = out
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("That couldn't start"))?;
    Ok(json!({ "ok": true, "jobId": job, "chatId": chat }))
}

async fn delegate_routed(cx: &Cx<'_>, agent: &str, r: Option<Routed>) -> AR {
    let Some(r) = r else {
        let who = if agent == "chief" { "Chief" } else { agent };
        return Ok(
            json!({ "ok": true, "did": format!("That isn't a command {who} knows: type it without the slash and {who} will answer in chat") }),
        );
    };
    let (name, body, did) = match r {
        Routed::Answer(t) => return Ok(json!({ "ok": true, "did": t, "answer": t })),
        Routed::Action { action, body, did } => (action, body, did),
    };
    let Some(need) = routed_need(&name) else {
        return Ok(json!({ "ok": true, "did": format!("{name} isn't wired yet") }));
    };
    if cx.s.role < need {
        return Err(bad("You can look but not change things here"));
    }
    if super::need(&name).is_none() {
        // Its area isn't ported yet: say so as the app says an action it doesn't have.
        return Ok(json!({ "ok": true, "did": format!("{name} isn't wired yet") }));
    }
    let out = super::run(cx, &name, &body).await?;
    let mut r = json!({ "ok": true, "did": did, "action": name });
    if let Some(j) = out.get("jobId").filter(|j| js::truthy(j)) {
        r["jobId"] = j.clone();
    }
    Ok(r)
}

/// chief.delegate: `{ agent, ask }`.
pub async fn chief_delegate(cx: &Cx<'_>, b: &Value) -> AR {
    let agent = match g(b, "agent") {
        Value::Null => "chief".to_owned(),
        v => sv(v),
    };
    delegate(cx, &agent, &sv(g(b, "ask"))).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn items_are_read_like_the_app() {
        assert_eq!(
            items_in(r#"track "a b" and "c""#, r"\bkeywords?\b"),
            vec!["a b", "c"]
        );
        assert_eq!(
            items_in(
                "track these keywords: contract software, clm tool and the redlining",
                r"\bkeywords?\b"
            ),
            vec!["contract software", "clm tool", "redlining"]
        );
        assert_eq!(
            items_in("stop tracking clm tool please", r"\bkeywords?\b"),
            vec!["clm tool"]
        );
    }

    /// Free-typed words are never a shortcut (the owner's rule): only a slash command is read here.
    #[test]
    fn only_slash_commands_are_shortcuts() {
        for free in [
            "check the competitors",
            "track \"contract software\"",
            "what keywords am I tracking?",
            "write the pricing page",
            "how do we rank for clm tool",
            "  see /blog/pricing for the page",
            "/",
            "/ check",
            "//x",
        ] {
            assert_eq!(slash(free), None, "{free}");
        }
        assert_eq!(
            slash("/check the competitors"),
            Some("check the competitors")
        );
        assert_eq!(slash("  /track \"clm tool\" "), Some("track \"clm tool\""));
    }
}
