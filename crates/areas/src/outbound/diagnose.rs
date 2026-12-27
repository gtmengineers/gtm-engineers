//! Results diagnosis (Node `outbound/diagnose.ts`): names the one broken step, checked in order (list → deliverability →
//! offer → copy → follow-up), with the number that shows it and the fix. Pure: numbers in, answer out.

use crate::toolkit::js;
use serde_json::{Map, Value, json};

pub const LIMITS: [(&str, f64); 12] = [
    ("min_contacts", 100.),
    ("bounce", 0.03),
    ("fit", 0.5),
    ("spam_reply", 0.005),
    ("low_reply", 0.01),
    ("positive_share", 0.25),
    ("meetings_share", 0.3),
    ("slow_minutes", 240.),
    ("pcpl_good", 500.),
    ("pcpl_broken", 1000.),
    ("pcpl_judge", 2000.),
    ("circle_days", 42.),
];

#[derive(Debug, Clone)]
pub struct Limits(pub Vec<(&'static str, f64)>);
impl Limits {
    pub fn get(&self, k: &str) -> f64 {
        self.0
            .iter()
            .find(|(x, _)| *x == k)
            .map_or(f64::NAN, |x| x.1)
    }
    pub fn json(&self) -> Value {
        Value::Object(
            self.0
                .iter()
                .map(|(k, v)| ((*k).to_owned(), js::jnum(*v)))
                .collect::<Map<_, _>>(),
        )
    }
}
impl Default for Limits {
    fn default() -> Self {
        Limits(LIMITS.to_vec())
    }
}

/// The workspace's own limits over the defaults; anything missing or odd keeps the default.
pub fn limits_of(saved: &Value) -> Limits {
    let mut out = Limits::default();
    for (k, v) in out.0.iter_mut() {
        let x = match saved.get(*k) {
            None => f64::NAN,
            Some(x) => js::to_number(x),
        };
        if x.is_finite() && x >= 0. {
            *v = x;
        }
    }
    let good = out.get("pcpl_good");
    if out.get("pcpl_broken") < good
        && let Some(b) = out.0.iter_mut().find(|(k, _)| *k == "pcpl_broken")
    {
        b.1 = good;
    }
    out
}

pub fn step_name(s: &str) -> &'static str {
    match s {
        "list" => "The list",
        "deliverability" => "Deliverability",
        "offer" => "The offer",
        "copy" => "The copy",
        _ => "Follow-up",
    }
}

pub fn band(pcpl: Option<f64>, l: &Limits) -> Option<&'static str> {
    let p = pcpl?;
    Some(if p < l.get("pcpl_good") {
        "good"
    } else if p <= l.get("pcpl_broken") {
        "okay"
    } else {
        "broken"
    })
}
pub fn pcpl_of(contacts: f64, positive: f64) -> Option<f64> {
    (positive != 0.).then(|| js::round(contacts / positive))
}
fn pc(x: f64) -> String {
    let fixed = js::to_fixed(x * 100., if x > 0. && x < 0.1 { 1 } else { 0 });
    format!("{}%", js::num_str(fixed.parse::<f64>().unwrap_or(f64::NAN)))
}
fn n(x: f64) -> String {
    // `+ 0.0` turns a -0 from the sums into 0 (Node's counts were never negative zero: "-0 emailed so far").
    js::locale(x + 0.0)
}

#[derive(Debug, Clone, Default)]
pub struct Group {
    pub key: String,
    pub name: String,
    pub contacts: f64,
    pub positive: f64,
    pub bounces: Option<f64>,
    pub emails: Option<f64>,
    pub href: Option<String>,
}
#[derive(Debug, Clone, Default)]
pub struct Input {
    pub contacts: f64,
    pub emails: Option<f64>,
    pub replies: f64,
    pub positive: f64,
    pub bounces: f64,
    pub meetings: f64,
    pub fit: Option<(f64, f64)>,
    pub median_reply_minutes: Option<f64>,
    pub groups: Vec<Group>,
    pub others: Option<(Option<f64>, f64)>,
}

fn sent_of(g: &Group) -> f64 {
    match g.emails {
        Some(e) if e != 0. => e,
        _ => g.contacts,
    }
}

pub fn diagnose(d: &Input, l: &Limits) -> Value {
    let pcpl = pcpl_of(d.contacts, d.positive);
    let mut scored: Vec<(&Group, Option<f64>, &str)> = d
        .groups
        .iter()
        .filter(|g| g.contacts >= 200.)
        .filter_map(|g| {
            let p = pcpl_of(g.contacts, g.positive);
            let b = match p {
                None => (g.contacts >= 500.).then_some("broken"),
                Some(_) => band(p, l),
            };
            b.map(|b| (g, p, b))
        })
        .collect();
    let inf = |p: Option<f64>| p.unwrap_or(f64::INFINITY);
    scored.sort_by(|a, b| {
        inf(b.1)
            .partial_cmp(&inf(a.1))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let worst = match scored.first() {
        Some((g, p, b)) if *b != "good" => {
            json!({ "name": g.name, "pcpl": p.map_or(Value::Null, js::jnum), "band": b })
        }
        _ => Value::Null,
    };
    let pv = pcpl.map_or(Value::Null, js::jnum);
    let bv = band(pcpl, l).map_or(Value::Null, Value::from);
    let vs = match (d.others, pcpl) {
        (Some((Some(o), _)), Some(_)) if o != 0. => format!(" · others like you: 1 per {}", n(o)),
        _ => String::new(),
    };
    let out = |step: Option<&str>, title: &str, why: String, fix: Value| json!({ "step": step, "title": title, "why": why, "fix": fix, "pcpl": pv, "band": bv, "worst": worst });
    let fix = |label: String, href: &str| json!({ "label": label, "href": href });
    let step = |s: &str, why: String, f: Value| out(Some(s), step_name(s), why, f);

    if d.contacts < l.get("min_contacts") {
        return out(
            None,
            "Too early to tell",
            format!(
                "{} emailed so far; judged after {}",
                n(d.contacts),
                n(l.get("min_contacts"))
            ),
            Value::Null,
        );
    }
    // 1. The list
    let denom = match d.emails {
        Some(e) if e != 0. => e,
        _ => d.contacts,
    };
    let bounce = d.bounces / denom.max(1.);
    if bounce > l.get("bounce") {
        let rate = |g: &Group| g.bounces.unwrap_or(0.) / sent_of(g).max(1.);
        let mut gs: Vec<&Group> = d
            .groups
            .iter()
            .filter(|x| x.href.is_some() && sent_of(x) >= 50.)
            .collect();
        gs.sort_by(|a, b| {
            rate(b)
                .partial_cmp(&rate(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let f = match gs.first() {
            Some(g) => fix(
                format!("Check the emails in {}", g.name),
                g.href.as_deref().unwrap_or(""),
            ),
            None => fix("Plan a better list".into(), "/outbound/plan"),
        };
        return step(
            "list",
            format!(
                "{} bounced (keep under {}): the list or its emails are bad",
                pc(bounce),
                pc(l.get("bounce"))
            ),
            f,
        );
    }
    if let Some((judged, keep)) = d.fit
        && judged >= 50.
        && keep / judged < l.get("fit")
    {
        return step(
            "list",
            format!(
                "Only {} of the people emailed fit your ICP",
                pc(keep / judged)
            ),
            fix("Plan a better list".into(), "/outbound/plan"),
        );
    }
    // 2. Deliverability
    let reply = d.replies / d.contacts;
    if d.contacts >= 200. && reply < l.get("spam_reply") {
        return step(
            "deliverability",
            format!(
                "{} replied (under {} usually means spam)",
                pc(reply),
                pc(l.get("spam_reply"))
            ),
            fix(
                "Open the deliverability checklist".into(),
                "/outbound/sending?tab=checks",
            ),
        );
    }
    // 3. The offer
    let pos_share = if d.replies != 0. {
        d.positive / d.replies
    } else {
        0.
    };
    if reply >= l.get("low_reply") && pos_share < l.get("positive_share") {
        return step(
            "offer",
            format!(
                "{} reply, but only {} of replies are positive{}{vs}",
                pc(reply),
                pc(pos_share),
                pcpl.map_or(String::new(), |p| format!(" (1 per {})", n(p)))
            ),
            fix("Rework your offer".into(), "/outbound/settings?tab=offer"),
        );
    }
    // 4. The copy
    if reply < l.get("low_reply") {
        return step(
            "copy",
            format!(
                "{} replied with a clean list: the email isn't landing with them",
                pc(reply)
            ),
            fix("Test a new angle".into(), "/outbound/plays"),
        );
    }
    // 5. Follow-up
    if d.positive >= 5. && d.meetings / d.positive < l.get("meetings_share") {
        return step(
            "follow_up",
            format!(
                "{} meetings from {} positive replies",
                n(d.meetings),
                n(d.positive)
            ),
            fix("Answer your replies".into(), "/outbound/inbox"),
        );
    }
    if let Some(m) = d.median_reply_minutes
        && m > l.get("slow_minutes")
    {
        return step(
            "follow_up",
            format!(
                "Replies wait {} h for an answer (aim for under {} h)",
                js::num_str(js::round(m / 60.)),
                js::num_str(js::round(l.get("slow_minutes") / 60.))
            ),
            fix("Answer your replies".into(), "/outbound/inbox"),
        );
    }
    if let Some(p) = pcpl
        && p > l.get("pcpl_broken")
    {
        return step(
            "offer",
            format!(
                "1 lead per {} people (over {} is broken){vs}",
                n(p),
                n(l.get("pcpl_broken"))
            ),
            fix("Rework your offer".into(), "/outbound/settings?tab=offer"),
        );
    }
    let mut best: Vec<&Group> = d
        .groups
        .iter()
        .filter(|g| g.href.is_some() && g.positive != 0.)
        .collect();
    best.sort_by(|a, b| {
        inf(pcpl_of(a.contacts, a.positive))
            .partial_cmp(&inf(pcpl_of(b.contacts, b.positive)))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let why = match pcpl {
        Some(p) if p != 0. => format!(
            "1 lead per {} people ({}){vs}",
            n(p),
            if band(pcpl, l) == Some("good") {
                format!("under {}: scale it", n(l.get("pcpl_good")))
            } else {
                format!(
                    "{}–{}: okay, test a sharper segment",
                    n(l.get("pcpl_good")),
                    n(l.get("pcpl_broken"))
                )
            }
        ),
        _ => "No leads yet".into(),
    };
    out(
        None,
        "Nothing broken",
        why,
        best.first().map_or(Value::Null, |g| {
            fix(format!("Scale {}", g.name), g.href.as_deref().unwrap_or(""))
        }),
    )
}
