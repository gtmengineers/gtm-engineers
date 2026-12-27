//! The six email frameworks (Node `outbound/frameworks.ts`): what each needs, how the AI shapes the personal part, and
//! a plain stand-in (WRITER=mock) that writes plain lines from real facts only.

use super::similarity::overlap;
use super::spin::{hash, versions_of};
use serde_json::{Value, json};
use std::sync::LazyLock;

pub struct Framework {
    pub id: i64,
    pub name: &'static str,
    pub short: &'static str,
    pub needs: &'static [&'static str],
    pub shape: &'static str,
    pub ps: bool,
}

pub const FRAMEWORKS: [Framework; 6] = [
    Framework {
        id: 1,
        name: "Lead magnet + case study",
        short: "Case study",
        needs: &["proof", "asset"],
        ps: false,
        shape: "One line tying their situation to a named result from the proof, then offer the asset (case study, playbook, video) as the reason to reply.",
    },
    Framework {
        id: 2,
        name: "One-liner free offer + PS proof",
        short: "Free offer",
        needs: &["front_end"],
        ps: true,
        shape: "One or two short lines: what you'll do for them free or cheap, in the buyer's words. The proof goes in the PS, not here.",
    },
    Framework {
        id: 3,
        name: "Direct offer + guarantee",
        short: "Guarantee",
        needs: &["guarantee"],
        ps: false,
        shape: "State the promised outcome plainly and the risk reversal (what happens if it doesn't work). No hype.",
    },
    Framework {
        id: 4,
        name: "Pain question + solution + PS proof",
        short: "Pain question",
        needs: &["pain"],
        ps: true,
        shape: "Open with a short question about a pain this kind of company has, then one line on how it's solved. Proof goes in the PS.",
    },
    Framework {
        id: 5,
        name: "Touchpoint + observed issue",
        short: "Observed issue",
        needs: &["signal"],
        ps: false,
        shape: "Mention one specific thing you noticed about them (from the facts), the issue it usually causes, and the offer in one line.",
    },
    Framework {
        id: 6,
        name: "Market insight",
        short: "Market insight",
        needs: &["signal"],
        ps: false,
        shape: "Lead with the signal (funding, news, hiring, job change) and what companies at that moment usually need next, then the offer.",
    },
];
pub fn framework(id: i64) -> &'static Framework {
    FRAMEWORKS
        .iter()
        .find(|f| f.id == id)
        .unwrap_or(&FRAMEWORKS[1])
}
pub fn frameworks_json() -> Value {
    Value::Array(
        FRAMEWORKS
            .iter()
            .map(|f| json!({ "id": f.id, "name": f.name, "ps": f.ps }))
            .collect(),
    )
}

pub fn need_label(n: &str) -> &'static str {
    match n {
        "proof" => "a result in Proof",
        "asset" => "an asset link",
        "front_end" => "a free or cheap first step",
        "guarantee" => "a promise with a guarantee",
        "pain" => "a pain from your ICP",
        _ => "a signal or research on each person",
    }
}

pub struct Have<'a> {
    pub proof: bool,
    pub asset: bool,
    pub kind: &'a str,
    pub guarantee: bool,
    pub pain: bool,
    pub signal: bool,
}
/// Which frameworks this offer and list can feed.
pub fn available(h: &Have) -> Vec<&'static Framework> {
    let ok = |n: &str| match n {
        "proof" => h.proof,
        "asset" => h.asset,
        "front_end" => h.kind == "front_end" || h.kind == "free_sample",
        "guarantee" => h.guarantee,
        "pain" => h.pain,
        _ => h.signal,
    };
    FRAMEWORKS
        .iter()
        .filter(|f| f.needs.iter().all(|n| ok(n)))
        .collect()
}

pub struct PromptIn<'a> {
    pub promise: &'a str,
    pub asset: Option<&'a str>,
    pub proof: Option<&'a str>,
    pub avoid: &'a [String],
    pub reasons: &'a [String],
}
/// The writer's prompt for one person's personal part.
pub fn writer_prompt(f: &Framework, o: &PromptIn) -> String {
    let mut parts = vec![
        format!(
            "Write the personal middle of one cold email, framework \"{}\": {}",
            f.name, f.shape
        ),
        format!(
            "The offer: {}{}.{}",
            o.promise,
            o.asset
                .filter(|a| !a.is_empty())
                .map_or(String::new(), |a| format!(" (asset: {a})")),
            o.proof
                .filter(|p| !p.is_empty() && !f.ps)
                .map_or(String::new(), |p| format!(" Proof you may use: {p}."))
        ),
        "1 to 3 sentences, 15 to 30 words. No greeting, no ask, no sign-off, no PS: those are added after. No em or en dashes, no exclamation marks, no flattery, nothing invented beyond the facts. Vary sentence structure; never start with \"I hope\" or \"I noticed\".".into(),
    ];
    if !o.avoid.is_empty() {
        parts.push(format!(
            "It must read differently from these emails already written for the same campaign:\n{}",
            o.avoid
                .iter()
                .map(|a| format!("- {a}"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    if !o.reasons.is_empty() {
        parts.push(format!(
            "The last version failed these checks, fix them: {}.",
            o.reasons.join("; ")
        ));
    }
    parts.push("Reply as JSON: {\"text\": \"...\"}".into());
    parts.join("\n\n")
}

fn low(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
fn re(p: &str) -> regex::Regex {
    regex::Regex::new(p).expect("re")
}

/// Review's "why here" line as a phrase: "Hiring a revops lead, posted 2026-10-28" → "Acme is hiring a revops lead".
pub fn signal_phrase(raw: &str, co: &str) -> String {
    static POSTED: LazyLock<regex::Regex> = LazyLock::new(|| re(r"(?i),?\s*posted \S+"));
    static PAREN: LazyLock<regex::Regex> = LazyLock::new(|| re(r"\s*\([^)]*\)\s*$"));
    let first = raw.split(" · ").next().unwrap_or("");
    let first = POSTED.replace(first, "");
    let first = PAREN.replace(&first, "");
    let first = first.strip_suffix('.').unwrap_or(&first);
    let first = crate::toolkit::js::trim(first);
    if first.is_empty() {
        return String::new();
    }
    let l = first.to_lowercase();
    if l.starts_with("hiring ") {
        return format!("{co} is {}", low(first));
    }
    if l.starts_with("raised ") {
        return format!("{co} {}", low(first));
    }
    if l.starts_with("moved to ") {
        return format!("you {}", low(first));
    }
    first.to_owned()
}

fn clean(t: &str) -> String {
    static DOT: LazyLock<regex::Regex> = LazyLock::new(|| re(r"\s*·\s*"));
    let t = DOT.replace_all(t, ", ");
    let t = t.strip_suffix('.').unwrap_or(&t);
    crate::toolkit::js::trim(t).to_owned()
}

pub struct Facts<'a> {
    pub company: &'a str,
    pub title: Option<&'a str>,
    pub signal: Option<&'a str>,
    pub promise: &'a str,
    pub proof: Option<&'a str>,
}

/// The stand-in writer: plain lines from the facts, several shapes per framework.
pub fn mock_middle(
    f: &Framework,
    facts: &Facts,
    attempt: u64,
    avoid: &[String],
    shorter: bool,
) -> String {
    let co = if facts.company.is_empty() {
        "your team"
    } else {
        facts.company
    };
    let sig = signal_phrase(facts.signal.unwrap_or(""), co);
    let verb = low(&clean(facts.promise));
    let verb = verb
        .strip_prefix("we ")
        .or_else(|| verb.strip_prefix("to "))
        .unwrap_or(&verb)
        .to_owned();
    let proof = clean(facts.proof.unwrap_or(""));
    let role = facts
        .title
        .filter(|t| !t.is_empty())
        .map_or_else(|| "ops lead".to_owned(), str::to_lowercase);
    let opener = if !sig.is_empty() {
        format!("{{Saw that|Noticed|Read that|Spotted that|Caught that}} {sig}.")
    } else {
        format!(
            "{{Had a look at|Spent a minute on|Came across|Looked into}} {co} {{this week|today|recently}}."
        )
    };
    let a_src = match f.id {
        1 => format!(
            "{{Teams like|Companies such as|Groups like}} {co} {{often ask|usually ask|tend to ask}} how {}.",
            if proof.is_empty() {
                "a similar team got there".to_owned()
            } else {
                low(&proof)
            }
        ),
        3 => format!(
            "{{A straight offer|One promise|Simple terms|A plain deal}} for {co}{{.|, no fine print.}}"
        ),
        4 => format!(
            "{{Does {co} still {{track|chase|handle}}|Is {co} still {{tracking|chasing|handling}}}} {{renewals|contracts|this}} {{by hand|in spreadsheets|over email}}?"
        ),
        5 => opener,
        6 => {
            if !sig.is_empty() {
                format!(
                    "{{After|With|Following}} {sig}, {{the next quarter gets busy|timing matters|things move fast}}."
                )
            } else {
                format!(
                    "{co} {{looks|seems}} {{to be growing|busy|on the move}} {{lately|this year}}."
                )
            }
        }
        _ => format!(
            "{{A thought for|One idea for|A small offer for|Quick idea for|Something for}} {co}{{.|, briefly.}}"
        ),
    };
    let b_src = match f.id {
        1 => format!(
            "{{We wrote it up|It's written up|There's a write-up}} for {role}s{{, five minutes to read|, numbers included|, step by step}}."
        ),
        3 => format!(
            "We {verb}{{, and if it doesn't land|, and if we miss}}{{, {co} doesn't pay|, the fee comes back|, you owe nothing}}."
        ),
        4 => format!(
            "{{{{We|Our team can}} {verb}{{ instead| so it stops|}}.|{{We fix that|That's our part|We handle that}}: {verb}.}}"
        ),
        5 => format!(
            "{{That usually lands on|It tends to stretch|That often piles onto}} the {role}{{ at {co}|}}{{, so we|, which is why we|; we}} {verb}."
        ),
        6 => format!(
            "{{Companies like|Teams like|Firms like}} {co} {{usually|tend to|often}} {verb} {{next|then|early}}."
        ),
        _ => format!(
            "{{{{We'd|We can|Happy to}} {verb}{{, you judge it| to show it works|}}.|{{First step is on us|We'd start for free|No cost to try}}: {verb}.}}"
        ),
    };
    let (a, b) = (versions_of(&a_src), versions_of(&b_src));
    static WS: LazyLock<regex::Regex> = LazyLock::new(|| re(r"\s+"));
    static DOTS: LazyLock<regex::Regex> = LazyLock::new(|| re(r"\.\."));
    static SP_P: LazyLock<regex::Regex> = LazyLock::new(|| re(r"\s+([,.?])"));
    let tidy = |t: &str| -> String {
        let t = WS.replace_all(t, " ");
        let t = t.replace(['—', '–'], ",");
        let t = DOTS.replace_all(&t, ".");
        let t = SP_P.replace_all(&t, "$1");
        crate::toolkit::js::trim(&t).to_owned()
    };
    let seed = format!("{co}{}{sig}", facts.title.unwrap_or(""));
    let pick = |v: &[String], h: u64| -> String {
        if v.is_empty() {
            "undefined".into()
        } else {
            v[(h % v.len() as u64) as usize].clone()
        }
    };
    let cand = |k: usize| {
        tidy(&format!(
            "{} {}",
            pick(&a, u64::from(hash(&format!("{seed}:a{k}")))),
            pick(&b, u64::from(hash(&format!("{seed}:b{k}"))))
        ))
    };
    let words = |t: &str| t.split(' ').count();
    if shorter && avoid.is_empty() {
        let c: Vec<String> = (0..40).map(cand).collect();
        return c.into_iter().min_by_key(|x| words(x)).unwrap_or_default();
    }
    if !avoid.is_empty() {
        let (mut best, mut score) = (String::new(), 2.);
        let cands: Vec<String> = (0..80).map(cand).collect();
        let min_w = cands.iter().map(|c| words(c)).min().unwrap_or(0);
        for t in cands {
            if shorter && words(&t) > min_w + 2 {
                continue;
            }
            let sc = avoid
                .iter()
                .map(|o| overlap(&t, o))
                .fold(f64::NEG_INFINITY, f64::max);
            if sc < score {
                score = sc;
                best = t;
            }
        }
        return best;
    }
    tidy(&format!(
        "{} {}",
        pick(&a, u64::from(hash(&format!("{seed}:a"))) + attempt),
        pick(&b, u64::from(hash(&format!("{seed}:b"))) + attempt * 7)
    ))
}
