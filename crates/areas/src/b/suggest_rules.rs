//! The rules every proactive suggestion goes through, so the agents watch all the time but speak rarely:
//! what each kind is (agent, lane, whether it fades if it waits, its threshold in words), the shared noise rules for
//! metric watchers (usual level, floors, settled days, two windows, no alerts from a re-sync), and the small maths the
//! lanes and the AI check use. Pure functions plus a few reads; nothing here writes.
use super::R;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde_json::Value;
use sqlx::PgPool;

/// Where a message goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lane {
    /// Urgent, sure, and fades if it waits: a chat message and a desktop notification at the next break.
    Now,
    /// Clear and worth doing, not urgent: a chat message at the next break.
    Next,
    /// Slow trends, low urgency, anything over the daily cap: the brief or a "since this morning" digest.
    Digest,
}
impl Lane {
    pub fn as_str(self) -> &'static str {
        match self {
            Lane::Now => "now",
            Lane::Next => "next",
            Lane::Digest => "digest",
        }
    }
    pub fn of(s: &str) -> Lane {
        match s {
            "now" => Lane::Now,
            "next" => Lane::Next,
            _ => Lane::Digest,
        }
    }
}

/// A threshold the person can change, in words.
#[derive(Debug, Clone, Copy)]
pub struct Th {
    pub value: f64,
    pub unit: &'static str,
    /// "{value}" is filled in.
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
}

/// What a kind of suggestion is.
#[derive(Debug, Clone, Copy)]
pub struct Meta {
    pub kind: &'static str,
    pub agent: &'static str,
    /// What it watches, for the "What I watch" list.
    pub title: &'static str,
    pub lane: Lane,
    /// Loses its value if it waits (a hot visit, a page out of Google): may go to the Now lane when urgent.
    pub decays: bool,
    /// The source named in a story about one account (CRM, Site visits, Email, Newsletter), if it joins one.
    pub story: Option<&'static str>,
    pub th: Option<Th>,
    /// The watcher (a group of kinds that read the same data) it belongs to.
    pub watcher: &'static str,
}

const fn m(
    kind: &'static str,
    agent: &'static str,
    title: &'static str,
    lane: Lane,
    decays: bool,
    watcher: &'static str,
) -> Meta {
    Meta {
        kind,
        agent,
        title,
        lane,
        decays,
        story: None,
        th: None,
        watcher,
    }
}
const fn th(value: f64, unit: &'static str, label: &'static str, min: f64, max: f64) -> Option<Th> {
    Some(Th {
        value,
        unit,
        label,
        min,
        max,
    })
}

/// Every kind, with its defaults.
pub const META: &[Meta] = &[
    m(
        "search.rankDrop",
        "search",
        "A tracked keyword falls 3 or more places",
        Lane::Next,
        false,
        "search",
    ),
    m(
        "search.nearPage1",
        "search",
        "A page sits just off page 1",
        Lane::Digest,
        false,
        "search",
    ),
    Meta {
        story: Some("Email"),
        ..m(
            "outbound.replyWaiting",
            "outbound",
            "A reply is waiting",
            Lane::Next,
            true,
            "outbound",
        )
    },
    m(
        "outbound.underPlan",
        "outbound",
        "A campaign sends far under its plan",
        Lane::Next,
        false,
        "outbound",
    ),
    m(
        "outbound.mailboxCap",
        "outbound",
        "A mailbox is near today's cap",
        Lane::Next,
        true,
        "outbound",
    ),
    Meta {
        story: Some("Site visits"),
        ..m(
            "abm.pricingVisits",
            "abm",
            "A target account visits your pricing page",
            Lane::Next,
            true,
            "abm",
        )
    },
    m(
        "abm.stageUp",
        "abm",
        "A target account moves up a stage",
        Lane::Next,
        false,
        "abm",
    ),
    m(
        "abm.noTouch",
        "abm",
        "An engaged account has had no touch",
        Lane::Next,
        false,
        "abm",
    ),
    m(
        "abm.findEmails",
        "abm",
        "People at a hot account have no email",
        Lane::Digest,
        false,
        "abm",
    ),
    m(
        "abm.emailSetup",
        "abm",
        "Email finding isn't set up",
        Lane::Digest,
        false,
        "abm",
    ),
    m(
        "linkedin.hotPost",
        "linkedin",
        "A post does better than usual",
        Lane::Next,
        true,
        "linkedin",
    ),
    m(
        "linkedin.nothingScheduled",
        "linkedin",
        "Nothing is scheduled on LinkedIn",
        Lane::Digest,
        false,
        "linkedin",
    ),
    m(
        "pr.competitorChanges",
        "pr",
        "A competitor changes their site or pricing",
        Lane::Digest,
        false,
        "competitors",
    ),
    m(
        "ads.competitorAds",
        "ads",
        "A competitor starts new ads",
        Lane::Digest,
        false,
        "competitors",
    ),
    m(
        "chief.together",
        "chief",
        "Several agents or sources see the same account",
        Lane::Next,
        true,
        "chief",
    ),
    m(
        "search.weeklyRanks",
        "search",
        "A weekly rank check would help",
        Lane::Digest,
        false,
        "schedules",
    ),
    m(
        "search.weeklyAi",
        "search",
        "A weekly AI answers check would help",
        Lane::Digest,
        false,
        "schedules",
    ),
    m(
        "search.followUp",
        "search",
        "What came of a suggestion you acted on",
        Lane::Digest,
        false,
        "follow-ups",
    ),
    m(
        "outbound.followUp",
        "outbound",
        "What came of a suggestion you acted on",
        Lane::Digest,
        false,
        "follow-ups",
    ),
    m(
        "abm.followUp",
        "abm",
        "What came of a suggestion you acted on",
        Lane::Digest,
        false,
        "follow-ups",
    ),
    m(
        "linkedin.followUp",
        "linkedin",
        "What came of a suggestion you acted on",
        Lane::Digest,
        false,
        "follow-ups",
    ),
    m(
        "newsletter.followUp",
        "newsletter",
        "What came of a suggestion you acted on",
        Lane::Digest,
        false,
        "follow-ups",
    ),
    m(
        "ads.followUp",
        "ads",
        "What came of a change you said yes to",
        Lane::Digest,
        false,
        "follow-ups",
    ),
    m(
        "chief.followUp",
        "chief",
        "What came of a change you said yes to",
        Lane::Digest,
        false,
        "follow-ups",
    ),
    m(
        "ads.wastedSearches",
        "ads",
        "Searches that cost money in Google Ads and bring nothing",
        Lane::Next,
        false,
        "googleAds",
    ),
    m(
        "chief.startLoop",
        "chief",
        "A connected tool nobody is improving yet",
        Lane::Digest,
        false,
        "loops",
    ),
    // CRM
    Meta {
        story: Some("CRM"),
        th: th(
            7.0,
            "days",
            "A deal has no email or call for {value} days",
            2.0,
            60.0,
        ),
        ..m(
            "abm.dealQuiet",
            "abm",
            "A deal goes quiet",
            Lane::Next,
            false,
            "crm",
        )
    },
    Meta {
        story: Some("CRM"),
        th: th(
            4.0,
            "days",
            "A buyer hasn't replied in {value} days",
            1.0,
            30.0,
        ),
        ..m(
            "outbound.buyerQuiet",
            "outbound",
            "A buyer stops replying",
            Lane::Next,
            false,
            "crm",
        )
    },
    Meta {
        story: Some("CRM"),
        th: th(
            30.0,
            "days",
            "A renewal is within {value} days and nobody has been in touch for 14",
            7.0,
            120.0,
        ),
        ..m(
            "abm.renewalRisk",
            "abm",
            "A renewal is near and nobody has been in touch",
            Lane::Next,
            false,
            "crm",
        )
    },
    Meta {
        story: Some("CRM"),
        th: th(
            20.0,
            "%",
            "A deal in your top {value}% by value is lost",
            5.0,
            100.0,
        ),
        ..m(
            "abm.bigDealLost",
            "abm",
            "A big deal is lost",
            Lane::Now,
            true,
            "crm",
        )
    },
    Meta {
        story: Some("CRM"),
        ..m(
            "abm.newWin",
            "abm",
            "A new win, with an offer to find lookalikes",
            Lane::Digest,
            false,
            "crm",
        )
    },
    // Search Console and the site
    m(
        "search.indexProblem",
        "search",
        "A new kind of indexing problem on your pages",
        Lane::Now,
        true,
        "site",
    ),
    Meta {
        th: th(
            20.0,
            "clicks a week",
            "A page with {value} clicks a week drops out of Google",
            5.0,
            1000.0,
        ),
        ..m(
            "search.pageDropped",
            "search",
            "A page drops out of Google",
            Lane::Now,
            true,
            "searchConsole",
        )
    },
    Meta {
        th: th(
            20.0,
            "%",
            "A page loses {value}% of its clicks for 2 weeks",
            5.0,
            90.0,
        ),
        ..m(
            "search.pageClicks",
            "search",
            "A page loses clicks",
            Lane::Next,
            false,
            "searchConsole",
        )
    },
    m(
        "search.brokenPage",
        "search",
        "A page with traffic returns an error",
        Lane::Now,
        true,
        "site",
    ),
    Meta {
        th: th(20.0, "%", "Sign-ups fall {value}% for 2 weeks", 5.0, 90.0),
        ..m(
            "search.signupsFalling",
            "search",
            "Form sign-ups fall",
            Lane::Next,
            false,
            "analytics",
        )
    },
    // Newsletter
    Meta {
        th: th(
            20.0,
            "%",
            "Opens or clicks drop {value}% on a send of 200 or more",
            5.0,
            90.0,
        ),
        ..m(
            "newsletter.openDrop",
            "newsletter",
            "Opens or clicks drop on a send",
            Lane::Next,
            false,
            "newsletter",
        )
    },
    Meta {
        th: th(
            5.0,
            "unsubscribes",
            "{value} or more unsubscribes on one send, twice the usual",
            2.0,
            500.0,
        ),
        ..m(
            "newsletter.unsubSpike",
            "newsletter",
            "Unsubscribes spike on a send",
            Lane::Next,
            false,
            "newsletter",
        )
    },
    Meta {
        story: Some("Newsletter"),
        th: th(
            2.0,
            "people",
            "{value} or more people from one account click in a week",
            1.0,
            50.0,
        ),
        ..m(
            "newsletter.accountEngaged",
            "newsletter",
            "Several people at one account click",
            Lane::Next,
            false,
            "newsletter",
        )
    },
    // Chief's sweeps
    Meta {
        th: th(
            12.0,
            "hours",
            "Open work untouched for {value} hours",
            2.0,
            168.0,
        ),
        ..m(
            "chief.staleWork",
            "chief",
            "Open work nobody touched",
            Lane::Digest,
            false,
            "chief",
        )
    },
    m(
        "chief.weeklyTrends",
        "chief",
        "Slow trends, in the Monday brief",
        Lane::Digest,
        false,
        "chief",
    ),
    m(
        "chief.lesson",
        "chief",
        "Your own posts show what works",
        Lane::Next,
        false,
        "posts",
    ),
    m(
        "chief.lessonCheck",
        "chief",
        "A lesson you kept isn't helping",
        Lane::Next,
        false,
        "posts",
    ),
];

pub fn meta(kind: &str) -> Option<&'static Meta> {
    META.iter().find(|m| m.kind == kind)
}
/// A kind's threshold: the person's, else the default (None for kinds without one).
pub fn threshold(kind: &str, watchers: &Value) -> Option<f64> {
    let t = meta(kind)?.th?;
    Some(
        watchers[kind]["threshold"]
            .as_f64()
            .filter(|v| *v >= t.min && *v <= t.max)
            .unwrap_or(t.value),
    )
}
/// The threshold in words ("A page loses 20% of its clicks for 2 weeks").
pub fn th_label(t: &Th, v: f64) -> String {
    t.label.replace("{value}", &num(v))
}
/// 20 → "20", 2.5 → "2.5", 1204 → "1,204".
pub fn num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        crate::toolkit::js::locale(v.round())
    } else {
        format!("{:.1}", v)
    }
}

/// The lane a card goes to by the rules: Now only when urgent and the kind fades if it waits; else the kind's own.
pub fn lane_for(kind: &str, urgent: bool) -> Lane {
    match meta(kind) {
        Some(m) if urgent && m.decays => Lane::Now,
        Some(m) if m.lane == Lane::Now && !urgent && !m.decays => Lane::Next,
        Some(m) => m.lane,
        None => Lane::Next,
    }
}

// ---- the noise rules -------------------------------------------------------------------------------------------

/// The usual level of a metric: median of earlier windows and the median absolute deviation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Usual {
    pub median: f64,
    pub mad: f64,
}
fn median(xs: &mut [f64]) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = xs.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        (xs[n / 2 - 1] + xs[n / 2]) / 2.0
    }
}
/// The usual level from 4–8 earlier windows (the most recent first); None with fewer than 4.
pub fn usual(prev: &[f64]) -> Option<Usual> {
    if prev.len() < 4 {
        return None;
    }
    let mut xs: Vec<f64> = prev.iter().take(8).copied().collect();
    let med = median(&mut xs);
    let mut dev: Vec<f64> = xs.iter().map(|x| (x - med).abs()).collect();
    Some(Usual {
        median: med,
        mad: median(&mut dev),
    })
}

/// What a metric watcher asks of a change.
#[derive(Debug, Clone, Copy)]
pub struct Gate {
    /// The smallest relative change worth a word (0.2 = 20%).
    pub rel: f64,
    /// The level the metric must reach (usual or now) for a change to count: tiny numbers never fire.
    pub floor: f64,
    /// How far outside the usual swing, in robust standard deviations.
    pub z: f64,
    /// The smallest spread used (so a flat history doesn't turn any wobble into a big z).
    pub min_scale: f64,
}
impl Gate {
    pub fn new(rel: f64, floor: f64, min_scale: f64) -> Self {
        Gate {
            rel,
            floor,
            z: 3.0,
            min_scale,
        }
    }
}

/// A change that passed the gate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Change {
    pub now: f64,
    pub usual: f64,
    /// (now − usual) / usual.
    pub rel: f64,
    pub z: f64,
}
impl Change {
    pub fn down(&self) -> bool {
        self.now < self.usual
    }
    pub fn dir(&self) -> &'static str {
        if self.down() { "down" } else { "up" }
    }
}

/// `now` against the earlier windows (most recent first): passes when it is far outside the usual swing (MAD z),
/// big enough relative to the usual, and the metric is above its floor.
pub fn changed(now: f64, prev: &[f64], g: Gate) -> Option<Change> {
    let u = usual(prev)?;
    if u.median.max(now) < g.floor || u.median <= 0.0 {
        return None;
    }
    let scale = (1.4826 * u.mad).max(g.min_scale);
    let z = (now - u.median) / scale;
    let rel = (now - u.median) / u.median;
    (z.abs() >= g.z && rel.abs() >= g.rel).then_some(Change {
        now,
        usual: u.median,
        rel,
        z,
    })
}

/// Windows newest first (`series[0]` is the latest settled week). A drop must hold for two windows in a row: the
/// latest and the one before both pass, the same way. A rise needs only the latest.
pub fn held(series: &[f64], g: Gate) -> Option<Change> {
    let latest = changed(*series.first()?, series.get(1..)?, g)?;
    if !latest.down() {
        return Some(latest);
    }
    let before = changed(*series.get(1)?, series.get(2..)?, g)?;
    before.down().then_some(latest)
}

/// Weekly sums of a daily series ending on `end` (inclusive), newest first: `n` windows of 7 days.
pub fn weeks(daily: &[(NaiveDate, f64)], end: NaiveDate, n: usize) -> Vec<f64> {
    let mut out = vec![0.0; n];
    for (d, v) in daily {
        let back = (end - *d).num_days();
        if back < 0 {
            continue;
        }
        let i = (back / 7) as usize;
        if i < n {
            out[i] += v;
        }
    }
    out
}

/// The last settled day: Search Console and Analytics revise the last 3 days, so the window ends 3 days back.
pub fn settled_end(today: NaiveDate, unsettled: i64) -> NaiveDate {
    today - Duration::days(unsettled)
}

/// A source is loading history (first load, a re-sync or a backfill), or did in the last day: its numbers aren't a
/// change in the world, so metric watchers on it stay silent.
pub async fn resyncing(db: &PgPool, co: &str, sources: &[&str], now: DateTime<Utc>) -> R<bool> {
    let n: i64 = sqlx::query_scalar(
        "select (select count(*) from wh.sources where company_id::text = $1 and source = any($2) and enabled and status in ('new', 'loading_history'))
              + (select count(*) from wh.sync_runs where company_id::text = $1 and source = any($2) and full_load and started_at > $3 - interval '1 day')",
    )
    .bind(co)
    .bind(sources)
    .bind(now)
    .fetch_one(db)
    .await?;
    Ok(n > 0)
}

/// A known-change window the person set (a launch, a site move, a holiday) overlaps `from`..`to`.
pub fn known_change(windows: &Value, from: NaiveDate, to: NaiveDate) -> Option<String> {
    windows.as_array()?.iter().find_map(|w| {
        let f = NaiveDate::parse_from_str(w["from"].as_str()?, "%Y-%m-%d").ok()?;
        let t =
            NaiveDate::parse_from_str(w["to"].as_str().unwrap_or(w["from"].as_str()?), "%Y-%m-%d")
                .ok()?;
        (f <= to && t >= from).then(|| w["label"].as_str().unwrap_or("").to_owned())
    })
}

// ---- the AI check ------------------------------------------------------------------------------------------------

/// Every number written in a text ("1,204", "38%", "$1.5" → "1204", "38", "1.5").
pub fn numbers(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        let t = cur.trim_end_matches(['.', ',']).replace(',', "");
        if !t.is_empty() && t.chars().any(|c| c.is_ascii_digit()) {
            let t = match t.parse::<f64>() {
                Ok(v) => num_plain(v),
                Err(_) => t,
            };
            out.push(t);
        }
        cur.clear();
    };
    let cs: Vec<char> = s.chars().collect();
    for (i, c) in cs.iter().enumerate() {
        let next_digit = cs.get(i + 1).is_some_and(|n| n.is_ascii_digit());
        if c.is_ascii_digit() || ((*c == ',' || *c == '.') && !cur.is_empty() && next_digit) {
            cur.push(*c);
        } else {
            flush(&mut cur, &mut out);
        }
    }
    flush(&mut cur, &mut out);
    out
}
fn num_plain(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}
/// The numbers in `text` that none of the facts holds (empty = every number checks out).
pub fn unchecked(text: &str, facts: &[String]) -> Vec<String> {
    let known: std::collections::HashSet<String> = facts.iter().flat_map(|f| numbers(f)).collect();
    numbers(text)
        .into_iter()
        .filter(|n| !known.contains(n))
        .collect()
}

// ---- picking among equals ----------------------------------------------------------------------------------------

/// A small seeded random source (the same pass picks the same way).
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.max(1))
    }
    pub fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        let (u, v) = (self.next_f64(), self.next_f64());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
    /// Gamma(shape, 1) (Marsaglia–Tsang).
    fn gamma(&mut self, k: f64) -> f64 {
        if k < 1.0 {
            let u = self.next_f64();
            return self.gamma(k + 1.0) * u.powf(1.0 / k);
        }
        let d = k - 1.0 / 3.0;
        let c = 1.0 / (9.0 * d).sqrt();
        loop {
            let x = self.normal();
            let v = (1.0 + c * x).powi(3);
            if v <= 0.0 {
                continue;
            }
            let u = self.next_f64();
            if u.ln() < 0.5 * x * x + d - d * v + d * v.ln() {
                return d * v;
            }
        }
    }
    /// A draw from Beta(a, b): Thompson sampling's guess at how often a kind gets acted on.
    pub fn beta(&mut self, a: f64, b: f64) -> f64 {
        let x = self.gamma(a.max(0.01));
        let y = self.gamma(b.max(0.01));
        if x + y <= 0.0 { 0.5 } else { x / (x + y) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_rules() {
        for k in super::super::suggest::KINDS {
            assert!(meta(k).is_some(), "{k} has no rules");
        }
        for m in META {
            assert!(
                super::super::suggest::KINDS.contains(&m.kind),
                "{} is not in KINDS",
                m.kind
            );
            assert!(m.kind.starts_with(&format!("{}.", m.agent)), "{}", m.kind);
        }
    }

    #[test]
    fn tiny_numbers_never_fire() {
        let g = Gate::new(0.2, 30.0, 1.0);
        // 6 clicks a week usually, 0 now: a 100% drop, but under the floor.
        assert_eq!(changed(0.0, &[6.0, 5.0, 7.0, 6.0, 6.0], g), None);
        // 400 usually with a tight swing, 250 now: fires.
        let c = changed(250.0, &[400.0, 410.0, 395.0, 405.0, 400.0], g).expect("fires");
        assert!(c.down() && (c.rel + 0.375).abs() < 1e-9);
    }

    #[test]
    fn mad_z_needs_to_be_far_outside_the_usual_swing() {
        let g = Gate::new(0.2, 30.0, 1.0);
        // A noisy history (300–500): 280 is 30% under the median but inside the swing.
        assert_eq!(
            changed(280.0, &[300.0, 500.0, 420.0, 350.0, 480.0, 310.0], g),
            None
        );
        // A steady history: the same 280 is far outside.
        assert!(changed(280.0, &[400.0, 402.0, 398.0, 401.0, 399.0], g).is_some());
        // Too few earlier windows: nothing.
        assert_eq!(changed(100.0, &[400.0, 400.0, 400.0], g), None);
        // Big z but under the relative floor (a 5% move on a flat line).
        assert_eq!(changed(380.0, &[400.0, 400.0, 400.0, 400.0], g), None);
    }

    #[test]
    fn a_drop_must_hold_two_windows() {
        let g = Gate::new(0.2, 30.0, 1.0);
        let one_bad_week = [250.0, 400.0, 402.0, 398.0, 401.0, 399.0, 400.0];
        assert_eq!(held(&one_bad_week, g), None);
        let two = [250.0, 260.0, 400.0, 402.0, 398.0, 401.0, 399.0, 400.0];
        assert!(held(&two, g).is_some());
        // A rise needs one window.
        let up = [600.0, 400.0, 402.0, 398.0, 401.0, 399.0];
        assert!(held(&up, g).is_some_and(|c| !c.down()));
    }

    #[test]
    fn weekly_windows_and_settled_days() {
        let end = NaiveDate::from_ymd_opt(2026, 12, 20).expect("d");
        let d = |n: i64| end - Duration::days(n);
        let daily = vec![
            (d(0), 1.0),
            (d(6), 2.0),
            (d(7), 4.0),
            (d(20), 8.0),
            (end + Duration::days(1), 100.0),
        ];
        assert_eq!(weeks(&daily, end, 3), vec![3.0, 4.0, 8.0]);
        let today = NaiveDate::from_ymd_opt(2026, 12, 24).expect("d");
        assert_eq!(
            settled_end(today, 3),
            NaiveDate::from_ymd_opt(2026, 12, 21).expect("d")
        );
    }

    #[test]
    fn known_change_windows() {
        let w =
            serde_json::json!([{ "from": "2026-12-10", "to": "2026-12-12", "label": "Site move" }]);
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").expect("d");
        assert_eq!(
            known_change(&w, d("2026-12-11"), d("2026-12-20")).as_deref(),
            Some("Site move")
        );
        assert_eq!(known_change(&w, d("2026-12-13"), d("2026-12-20")), None);
    }

    #[test]
    fn numbers_are_checked_against_the_facts() {
        assert_eq!(
            numbers("fell 38% (1,204 → 255), $1.50 on Dec 3."),
            vec!["38", "1204", "255", "1.5", "3"]
        );
        let facts = vec!["Clicks 1,204 → 255".to_owned(), "Down 38%".to_owned()];
        assert!(unchecked("Clicks fell 38% (1204 to 255).", &facts).is_empty());
        assert_eq!(
            unchecked("Clicks fell 40% (1,204 to 255).", &facts),
            vec!["40"]
        );
    }

    #[test]
    fn lanes_by_the_rules() {
        assert_eq!(lane_for("abm.pricingVisits", true), Lane::Now);
        assert_eq!(lane_for("abm.pricingVisits", false), Lane::Next);
        assert_eq!(lane_for("search.nearPage1", true), Lane::Digest);
        assert_eq!(lane_for("abm.bigDealLost", false), Lane::Now);
    }

    #[test]
    fn beta_draws_stay_between_0_and_1() {
        let mut r = Rng::new(7);
        let mean: f64 = (0..2000).map(|_| r.beta(9.0, 1.0)).sum::<f64>() / 2000.0;
        assert!((mean - 0.9).abs() < 0.03, "{mean}");
    }
}
