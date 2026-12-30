//! Ready-made plans for the Chief of staff and the rule that an outcome goal plans broadly.
//!
//! Building a content, cartoon or video system just by talking to the Chief of staff. Two starting plans:
//! Build a content system and Build a video system.
//! Each is where the Chief starts when a goal matches: it asks the template's questions (only what memory can't answer),
//! then adapts the steps, channels and repeat to the answers and the company, and shows ONE plan card as always. Prices
//! still come only from the plays catalogue (`play` + `count`).
//!
//! These are offers, never limits: anything a person thinks of, a
//! cartoon series included, is planned like anything else.
//!
//! Broad goals: for an outcome goal (meetings, demos, pipeline, leads, sign-ups) the Chief is told to plan across channels
//! ([`BROAD`]); a plan the person shaped another way is always shown ([`one_agent_note`]).
use crate::toolkit::js;
use serde_json::{Value, json};

/// One step of a ready-made plan: `(agent, what, play, count, repeats)`.
pub type TStep = (&'static str, &'static str, Option<&'static str>, u32, bool);

pub struct Template {
    /// The play id (`chief.<id>`, the Flows library's `?run=<id>`).
    pub id: &'static str,
    pub name: &'static str,
    pub line: &'static str,
    /// What the person says when they start it (sent to the Chief as their message).
    pub ask: &'static str,
    /// The questions to ask first, with their choices (only those memory can't answer).
    pub questions: &'static [(&'static str, &'static [&'static str])],
    pub steps: &'static [TStep],
    /// `(frequency, weekday, time)`.
    pub repeat: (&'static str, u8, &'static str),
}

pub const TEMPLATES: &[Template] = &[
    Template {
        id: "content_system",
        name: "Build a content system",
        line: "Keywords, articles, LinkedIn posts and the newsletter, on repeat",
        ask: "Build a content system",
        questions: &[
            (
                "Which channels?",
                &["Blog and search", "LinkedIn", "Newsletter", "All three"],
            ),
            (
                "How often?",
                &["Every weekday", "Weekly", "Every two weeks", "Monthly"],
            ),
        ],
        steps: &[
            (
                "search",
                "Plan the keywords and topic clusters the buyers search for (pillars first)",
                Some("search.keywords"),
                1,
                false,
            ),
            (
                "search",
                "Write this run's article from the plan, the next pillar or cluster page",
                Some("search.article"),
                1,
                true,
            ),
            (
                "linkedin",
                "Turn the article into 2 LinkedIn posts in the company's voice",
                Some("linkedin.post"),
                1,
                true,
            ),
            (
                "newsletter",
                "Plan the next newsletter issue around the article",
                Some("newsletter.plan"),
                1,
                true,
            ),
        ],
        repeat: ("weekly", 3, "09:00"),
    },
    Template {
        id: "video_system",
        name: "Build a video system",
        line: "A video style and scripts once, then a new clip and its post each run",
        ask: "Build a video system",
        questions: &[
            (
                "What kind of videos?",
                &[
                    "Motion-graphics ads",
                    "Short explainers",
                    "Product demo with a presenter",
                    "Talking head from your recording",
                ],
            ),
            (
                "How often?",
                &["Every weekday", "Weekly", "Every two weeks", "Monthly"],
            ),
        ],
        steps: &[
            (
                "creatives",
                "Set up the video style and write 4 short scripts from the site and the buyers' pains",
                None,
                0,
                false,
            ),
            (
                "creatives",
                "Make this run's video from the next script (make_video, the kind chosen)",
                Some("creatives.short"),
                1,
                true,
            ),
            (
                "linkedin",
                "Write the LinkedIn post that goes with the video",
                Some("linkedin.post"),
                1,
                true,
            ),
        ],
        repeat: ("biweekly", 4, "10:00"),
    },
];

/// The template with this id (`content_system`, or `chief.content_system`).
pub fn template(id: &str) -> Option<&'static Template> {
    let id = id.strip_prefix("chief.").unwrap_or(id);
    TEMPLATES.iter().find(|t| t.id == id)
}

/// A template as `plan_goal` arguments (the starting point the Chief adapts).
pub fn as_plan(t: &Template) -> Value {
    let steps: Vec<Value> = t
        .steps
        .iter()
        .map(|(agent, what, play, count, repeats)| {
            let mut s = json!({ "agent": agent, "what": what, "repeats": repeats });
            if let Some(p) = play {
                s["play"] = json!(p);
                if *count > 1 {
                    s["count"] = json!(count);
                }
            }
            s
        })
        .collect();
    let (frequency, weekday, time) = t.repeat;
    json!({ "goal": t.ask, "title": t.name.trim_start_matches("Build a ").to_owned(), "steps": steps,
        "repeat": { "frequency": frequency, "weekday": weekday, "time": time } })
}

/// The Chief's prompt words for the ready-made plans.
pub fn prompt() -> String {
    let list: Vec<String> = TEMPLATES
        .iter()
        .map(|t| {
            let qs: Vec<String> = t
                .questions
                .iter()
                .map(|(q, c)| format!("{q} ({})", c.join(" / ")))
                .collect();
            let steps: Vec<String> = t
                .steps
                .iter()
                .map(|(agent, what, play, _, repeats)| {
                    format!(
                        "{agent}: {what}{}{}",
                        play.map(|p| format!(" [{p}]")).unwrap_or_default(),
                        if *repeats { "" } else { " (once)" }
                    )
                })
                .collect();
            format!(
                "\"{}\": ask {}; start from: {}; repeat {} at {}",
                t.name,
                qs.join(", "),
                steps.join("; "),
                t.repeat.0,
                t.repeat.2
            )
        })
        .collect();
    format!(
        "Example plans, for when somebody wants exactly one of these; borrow what helps and change anything, and for any other \
         goal think it out yourself: {}.",
        list.join(". ")
    )
}

/// The Chief's words for an outcome goal: plan broadly across channels.
pub const BROAD: &str = "Outcome goals (more meetings, demos, pipeline, sign-ups, customers): unless the person named the \
     channels, think across channels rather than defaulting to one, and choose what fits this company and its buyers, few or \
     many, with the reason for each. What the person asked for always wins: \"just outbound\", or steps they set out \
     themselves, are planned exactly so.";

/// The loop, for any agent and any tool: find, change, check.
pub const LOOP: &str = "The loop (when somebody wants something to get better over time: ads, search traffic, posts, emails): \
     a repeating plan whose steps are 1 find what to change, from the numbers (company_data, ask_data), 2 show it and get \
     one yes, 3 make the change, 4 keep watching it (watch_change) and, each run, start from what the last changes did. \
     Weekly unless they say otherwise, few changes at a time so it's clear what worked. If the tool it needs isn't \
     connected, offer to connect it first.";

/// What `plan_goal` tells the Chief when an outcome goal's plan uses one agent (the Chief's own steps aside). Advice
/// beside the plan, never a refusal: the plan is shown either way.
pub fn one_agent_note(goal: &str, steps: &[Value]) -> Option<&'static str> {
    let mut agents: Vec<&str> = steps
        .iter()
        .filter_map(|s| s["agent"].as_str())
        .filter(|a| *a != "chief")
        .collect();
    agents.sort_unstable();
    agents.dedup();
    (outcome_goal(goal) && agents.len() < 2).then_some(
        "This plan uses one channel. If that's how the person wants it, leave it. If they left the channels to you, \
         update_plan now with the others that fit.",
    )
}

/// A goal measured in results, not in things made: meetings, demos, pipeline, leads, sign-ups, customers.
pub fn outcome_goal(goal: &str) -> bool {
    let g = goal.to_lowercase();
    [
        "meeting",
        "demo",
        "pipeline",
        "lead",
        "sign-up",
        "signup",
        "sign up",
        "customers",
        "opportunit",
        "booked call",
        "calls booked",
        "revenue",
        "deals",
    ]
    .iter()
    .any(|w| g.contains(w))
}

/// The plays tool's rows for the ready-made plans (each starts the Chief with its ask).
pub fn plays_rows() -> Vec<Value> {
    TEMPLATES
        .iter()
        .map(|t| {
            json!({ "agent": "Chief of staff", "agentKey": "chief", "name": t.name, "does": t.line,
                "link": format!("/agent?run={}", t.id) })
        })
        .collect()
}

/// The first words of a template's name, for a quick check that a goal names one.
pub fn names_one(goal: &str) -> Option<&'static Template> {
    let g = js::trim(goal).to_lowercase();
    TEMPLATES.iter().find(|t| {
        let key = t.name.trim_start_matches("Build a ").to_lowercase();
        g.contains(&key)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::b::goal_plans as gp;

    #[test]
    fn every_template_is_a_valid_priced_plan() {
        for t in TEMPLATES {
            let p = as_plan(t);
            let steps = gp::norm_steps(&p["steps"]).expect(t.id);
            assert_eq!(steps.len(), t.steps.len(), "{}", t.id);
            assert!(
                gp::norm_repeat(&p["repeat"]).expect(t.id).is_some(),
                "{}",
                t.id
            );
            for (s, (_, _, play, _, _)) in steps.iter().zip(t.steps) {
                if let Some(id) = play {
                    assert!(
                        crate::b::pb::any_goal::play_of(id).is_some(),
                        "{}: no play {id}",
                        t.id
                    );
                    // The play is this step's agent's own, so its price goes on the card.
                    assert_eq!(
                        s["play"].as_str(),
                        Some(*id),
                        "{}: {id} isn't its agent's",
                        t.id
                    );
                }
            }
            assert!(!t.questions.is_empty() && t.questions.len() <= 3);
            assert!(t.questions.iter().all(|(_, c)| (2..=5).contains(&c.len())));
            assert_eq!(
                template(&format!("chief.{}", t.id)).map(|x| x.id),
                Some(t.id)
            );
            assert_eq!(names_one(t.ask).map(|x| x.id), Some(t.id));
        }
        let pr = prompt();
        for n in ["Build a content system", "Build a video system"] {
            assert!(pr.contains(n), "{n}");
        }
    }

    #[test]
    fn one_channel_is_advice_never_a_refusal() {
        let one = |a: &str| json!({ "agent": a, "what": "x" });
        let goal = "Get me 10 meetings with fintech marketing leaders";
        assert!(one_agent_note(goal, &[one("outbound"), one("outbound")]).is_some());
        // The Chief's own step doesn't count as a second channel.
        assert!(one_agent_note("More demos", &[one("outbound"), one("chief")]).is_some());
        assert!(one_agent_note(goal, &[one("search"), one("linkedin"), one("outbound")]).is_none());
        // Not an outcome goal: a weekly video in one agent is fine.
        assert!(one_agent_note("Weekly video", &[one("creatives")]).is_none());
        assert!(BROAD.contains("think across channels") && BROAD.contains("always wins"));
    }

    /// "the idea is to not offer predetermined cartoon stuff". Nothing ready-made names one.
    #[test]
    fn no_ready_made_plan_offers_a_cartoon() {
        let all = format!("{} {BROAD} {}", prompt(), Value::Array(plays_rows()));
        assert!(!all.to_lowercase().contains("cartoon"));
    }
}
