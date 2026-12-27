//! The 1:1 program plan (Node `lib/abm-program.ts`): pure code, no AI and no I/O. Week 0 research, the 1:1 page and
//! the opening email to the champion, week 1 ads, weeks 1–2 an email per role and LinkedIn connects, weeks 3–4 a
//! high-friction touch and the mid-point check, weeks 4–6 case study and invite, week 8 the exit.
use crate::toolkit::js;
use serde_json::{Value, json};

pub const PROGRAM_ROLES: [&str; 5] = [
    "Champion",
    "Economic buyer",
    "Technical",
    "Legal / procurement",
    "User",
];
/// (key, name, weeks, line)
pub const TEMPLATES: [(&str, &str, i64, &str); 4] = [
    (
        "tier1",
        "Tier 1 · 8 weeks",
        8,
        "Research, 1:1 page, ads, an email per role, a high-friction touch, case study, invite",
    ),
    (
        "expansion",
        "Expansion",
        6,
        "A customer's other teams: champion intro, case study from their own team, exec email",
    ),
    (
        "stalled",
        "Stalled deal",
        4,
        "Re-open a quiet deal: new angle per role, exec-to-exec email, business case",
    ),
    (
        "event",
        "Event follow-up",
        3,
        "After an event: notes within a day, LinkedIn connects, invite to a follow-up",
    ),
];
pub const CHANNELS: [(&str, &str); 10] = [
    ("email", "Email"),
    ("linkedin", "LinkedIn connect"),
    ("ads", "Ads"),
    ("page", "1:1 page"),
    ("gift", "Gift"),
    ("exec-email", "Exec email"),
    ("video", "Video"),
    ("case-study", "Case study"),
    ("invite", "Invite"),
    ("call", "Call"),
];
pub fn channel_label(c: &str) -> Option<&'static str> {
    CHANNELS.iter().find(|x| x.0 == c).map(|x| x.1)
}
/// Emails are drafts that go to Review; everything else is a task for the owner.
pub fn is_draft_channel(c: &str) -> bool {
    matches!(c, "email" | "case-study" | "invite")
}

/// A person the plan may use.
#[derive(Clone, Debug, Default)]
pub struct PlanPerson {
    pub id: String,
    pub name: String,
    pub role: Option<String>,
    pub replied: bool,
    pub dnc: bool,
    pub left: bool,
}
#[derive(Clone, Debug, Default)]
pub struct PlanAccount {
    pub name: String,
    pub industry: String,
    pub employees: Option<f64>,
    pub signals: Vec<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct PlanTouch {
    pub week: i64,
    pub day: i64,
    pub channel: &'static str,
    pub role: Option<&'static str>,
    pub person_id: Option<String>,
    pub title: String,
    pub brief: String,
    pub owner: String,
}
#[derive(Clone, Debug)]
pub struct Plan {
    pub goal: String,
    pub pain: String,
    pub exit: Vec<String>,
    pub weeks: i64,
    pub touches: Vec<PlanTouch>,
}
impl Plan {
    /// The plan as Node's JSON (undefined keys left out).
    pub fn to_json(&self) -> Value {
        let touches: Vec<Value> = self
            .touches
            .iter()
            .map(|t| {
                let mut o = json!({ "week": t.week, "day": t.day, "channel": t.channel });
                if let Some(r) = t.role {
                    o["role"] = json!(r);
                }
                if let Some(p) = &t.person_id {
                    o["personId"] = json!(p);
                }
                o["title"] = json!(t.title);
                o["brief"] = json!(t.brief);
                o["owner"] = json!(t.owner);
                o
            })
            .collect();
        json!({ "goal": self.goal, "pain": self.pain, "exit": self.exit, "weeks": self.weeks, "touches": touches })
    }
}

/// `n.split(/\s+/)[0]`.
fn first(n: &str) -> String {
    n.split(js::is_ws).next().unwrap_or(n).to_owned()
}

fn in_role<'a>(people: &'a [PlanPerson], role: &str) -> Option<&'a PlanPerson> {
    people
        .iter()
        .find(|p| p.role.as_deref() == Some(role) && !p.dnc && !p.left && !p.replied)
}

fn pain_for(a: &PlanAccount, offer: &str) -> String {
    static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)hiring|raised|funding|new |started|pricing|demo").expect("re")
    });
    let sig = a.signals.iter().find(|s| RE.is_match(s));
    let ind = if a.industry.is_empty() {
        "their".to_owned()
    } else {
        a.industry.to_lowercase()
    };
    let size = match a.employees {
        Some(n) if n != 0. && !n.is_nan() => format!("{} people", js::num_str(n)),
        _ => "a team their size".into(),
    };
    let mut ch = ind.chars();
    let cap = match ch.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), ch.as_str()),
        None => String::new(),
    };
    let work = if offer.is_empty() { "this work" } else { offer };
    let base = format!(
        "{} runs {work} by hand: with {size} and no one owning it, things slip between teams. {cap} teams usually feel it at renewal or audit time.",
        a.name
    );
    match sig {
        Some(s) => format!("{base} Why now: {}.", s.strip_suffix('.').unwrap_or(s)),
        None => base,
    }
}

/// Fill the plan from a template. Touches are relative (week, day); callers turn them into dates.
pub fn build_plan(
    template: &str,
    a: &PlanAccount,
    people: &[PlanPerson],
    owner: &str,
    offer: &str,
) -> Plan {
    let t = TEMPLATES
        .iter()
        .find(|x| x.0 == template)
        .unwrap_or(&TEMPLATES[0]);
    let mut touches: Vec<PlanTouch> = vec![];
    let mut add = |week: i64,
                   day: i64,
                   channel: &'static str,
                   title: &str,
                   brief: &str,
                   role: Option<&'static str>| {
        let p = role.and_then(|r| in_role(people, r));
        let title = match p {
            Some(p) => title.replacen("{who}", &first(&p.name), 1),
            None => title.replacen(
                "{who}",
                &role.map_or("them".to_owned(), |r| format!("the {}", r.to_lowercase())),
                1,
            ),
        };
        touches.push(PlanTouch {
            week,
            day,
            channel,
            role,
            person_id: p.map(|p| p.id.clone()),
            title,
            brief: brief.into(),
            owner: owner.into(),
        });
    };
    let (ch, eb, tech, legal, user) = (
        Some("Champion"),
        Some("Economic buyer"),
        Some("Technical"),
        Some("Legal / procurement"),
        Some("User"),
    );
    match template {
        "tier1" => {
            add(
                0,
                0,
                "page",
                &format!("1:1 page for {}", a.name),
                &format!(
                    "A version of your page for {}: their name, a same-industry customer, one result.",
                    a.name
                ),
                None,
            );
            add(
                1,
                0,
                "ads",
                &format!("Add {} to ads", a.name),
                "Company-targeted LinkedIn ads to the buying committee's titles.",
                None,
            );
            add(
                0,
                0,
                "email",
                "Email {who}",
                "First email to the champion: the pain hypothesis and one customer result.",
                ch,
            );
            add(
                1,
                1,
                "linkedin",
                "Connect with {who} on LinkedIn",
                "A connect with no pitch.",
                ch,
            );
            add(
                1,
                3,
                "email",
                "Email {who}",
                "First email to the economic buyer: the cost of the problem in their words.",
                eb,
            );
            add(
                2,
                0,
                "linkedin",
                "Connect with {who} on LinkedIn",
                "A connect with no pitch.",
                eb,
            );
            add(
                2,
                1,
                "email",
                "Email {who}",
                "To the technical evaluator: how it fits their tools and security.",
                tech,
            );
            add(
                2,
                3,
                "email",
                "Follow up with {who}",
                "Second touch to the champion: a short useful idea, no ask.",
                ch,
            );
            add(
                3,
                1,
                "gift",
                "Send {who} a small gift",
                "Something useful for their team, with a handwritten note. A task for the owner.",
                ch,
            );
            add(
                3,
                3,
                "exec-email",
                "Exec email to {who}",
                "From your founder to theirs: two lines, one question.",
                eb,
            );
            add(
                4,
                1,
                "email",
                "Email {who}",
                "To legal or procurement: how contracts and security reviews usually go.",
                legal,
            );
            add(
                4,
                3,
                "case-study",
                "Case study to {who}",
                "The closest customer story, with the numbers from your Brain.",
                ch,
            );
            add(
                5,
                2,
                "email",
                "Email {who}",
                "To the people who'd use it day to day: what changes for them.",
                user,
            );
            add(
                6,
                1,
                "invite",
                "Invite {who} to a 20-minute session",
                "Invite to a working session on their own contracts.",
                ch,
            );
        }
        "expansion" => {
            add(
                0,
                0,
                "page",
                &format!("1:1 page for {}", a.name),
                "Their team's results so far, for the teams that don't use it yet.",
                None,
            );
            add(
                1,
                0,
                "email",
                "Ask {who} for an intro",
                "Ask your champion who else would get the same result.",
                ch,
            );
            add(
                1,
                2,
                "linkedin",
                "Connect with {who} on LinkedIn",
                "A connect with no pitch.",
                eb,
            );
            add(
                2,
                1,
                "case-study",
                "Case study to {who}",
                "Their own team's numbers, written up.",
                eb,
            );
            add(
                3,
                0,
                "exec-email",
                "Exec email to {who}",
                "From your founder: what their first team achieved.",
                eb,
            );
            add(
                4,
                1,
                "email",
                "Email {who}",
                "To the next team's day-to-day users.",
                user,
            );
            add(
                5,
                1,
                "invite",
                "Invite {who} to a review",
                "A quarterly review that includes the new team.",
                ch,
            );
        }
        "stalled" => {
            add(
                0,
                1,
                "email",
                "Email {who}",
                "A new angle on the deal: what changed since you last spoke.",
                ch,
            );
            add(
                1,
                0,
                "exec-email",
                "Exec email to {who}",
                "Exec-to-exec: is this still a priority this quarter?",
                eb,
            );
            add(
                1,
                2,
                "case-study",
                "Business case for {who}",
                "The cost of waiting, with a customer result.",
                eb,
            );
            add(
                2,
                1,
                "video",
                "Record a short video for {who}",
                "Two minutes, their own use case. A task for the owner.",
                ch,
            );
            add(
                3,
                0,
                "call",
                "Call {who}",
                "Ask straight: keep going, pause, or close it out.",
                ch,
            );
        }
        _ => {
            add(
                0,
                1,
                "email",
                "Notes to {who} from the event",
                "Within a day: what you talked about and one useful link.",
                ch,
            );
            add(
                0,
                1,
                "linkedin",
                "Connect with {who} on LinkedIn",
                "Mention the event.",
                ch,
            );
            add(
                0,
                2,
                "linkedin",
                "Connect with {who} on LinkedIn",
                "Mention the event.",
                eb,
            );
            add(
                1,
                1,
                "case-study",
                "Case study to {who}",
                "The customer story closest to what they asked about.",
                ch,
            );
            add(
                2,
                1,
                "invite",
                "Invite {who} to a follow-up",
                "A 20-minute follow-up on their own setup.",
                ch,
            );
        }
    }
    let weeks = t.2;
    let goal = match template {
        "expansion" => format!("A second team at {} live in {weeks} weeks", a.name),
        "stalled" => format!("A yes, a no or a date from {} in {weeks} weeks", a.name),
        "event" => format!("A follow-up meeting with {} in {weeks} weeks", a.name),
        _ => format!(
            "A first meeting with {}'s buying committee in {weeks} weeks",
            a.name
        ),
    };
    let exit: Vec<String> = if template == "stalled" {
        vec![
            "A date for the decision · keep the deal going".into(),
            "No answer by week 4 · close it out".into(),
            "They reply · every touch stops for them".into(),
        ]
    } else {
        vec![
            "A meeting or open deal · hand to the deal".into(),
            format!("Engaged but no meeting by week {weeks} · drop to tier 2"),
            format!("No engagement by week {weeks} · stop"),
            "Anyone replies · every touch stops for them".into(),
        ]
    };
    touches.sort_by_key(|x| x.week * 7 + x.day);
    Plan {
        goal,
        pain: pain_for(a, offer),
        exit,
        weeks,
        touches,
    }
}

const DAY: i64 = 86_400_000;
/// A touch's date from the program's start (ms).
pub fn touch_date_ms(start_ms: i64, week: i64, day: i64) -> i64 {
    start_ms + (week * 7 + day) * DAY
}
/// Which week the program is in (0-based).
pub fn program_week(start_ms: i64, now_ms: i64) -> i64 {
    ((now_ms - start_ms) as f64 / (7 * DAY) as f64)
        .floor()
        .max(0.) as i64
}
pub fn program_chip(state: &str, start_ms: i64, weeks: i64, now_ms: i64) -> String {
    match state {
        "draft" => "1:1 · plan to approve".into(),
        "ended" => "1:1 · ended".into(),
        "paused" => "1:1 · paused".into(),
        _ => format!(
            "1:1 · week {} of {weeks}",
            weeks.min(program_week(start_ms, now_ms) + 1)
        ),
    }
}

/// Week-4 check: under half the committee engaged → propose people for the empty or quiet roles.
pub fn coverage_check(people: &[PlanPerson], engaged: &[String]) -> Value {
    let total = PROGRAM_ROLES.len();
    let is_eng = |p: &PlanPerson| engaged.contains(&p.id);
    let has_role = |p: &PlanPerson, r: &str| p.role.as_deref() == Some(r);
    let n = PROGRAM_ROLES
        .iter()
        .filter(|r| people.iter().any(|p| has_role(p, r) && is_eng(p)))
        .count();
    let missing: Vec<&str> = PROGRAM_ROLES
        .iter()
        .copied()
        .filter(|r| !people.iter().any(|p| has_role(p, r) && !p.left && !p.dnc))
        .collect();
    let quiet: Vec<&str> = PROGRAM_ROLES
        .iter()
        .copied()
        .filter(|r| {
            people.iter().any(|p| has_role(p, r))
                && !people.iter().any(|p| has_role(p, r) && is_eng(p))
        })
        .collect();
    json!({
        "engaged": n, "total": total, "pct": js::round(n as f64 / total as f64 * 100.) as i64,
        "low": (n as f64) / (total as f64) < 0.5, "missing": missing, "quiet": quiet,
    })
}

/// Week-8 exit, proposed: a meeting or deal → hand to the deal; engaged → tier 2; quiet → stop.
pub fn propose_exit(has_deal: bool, replied: bool, stage: &str) -> Value {
    if has_deal || stage == "opportunity" {
        json!({ "outcome": "deal", "why": "There's an open deal · hand it to the deal owner" })
    } else if replied || stage == "engaged" {
        json!({ "outcome": "tier2", "why": "Engaged but no meeting yet · keep them warm in tier 2" })
    } else {
        json!({ "outcome": "stop", "why": "No engagement in the program · stop and free the slot" })
    }
}
