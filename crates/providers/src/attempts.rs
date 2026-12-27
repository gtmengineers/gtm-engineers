use serde::{Deserialize, Serialize};
/// Charge row replacing `pipeline/engine/providers/attempts.ts:7-10,33`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attempt {
    pub provider: String,
    pub what: String,
    pub outcome: Outcome,
    pub usd: f64,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "js_number")]
    pub rows: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
/// Numbers as JavaScript writes them: a whole number has no `.0` (Node writes `"rows":2`).
fn js_number<S: serde::Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match v {
        Some(n) if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 => {
            s.serialize_i64(*n as i64)
        }
        Some(n) => s.serialize_f64(*n),
        None => s.serialize_none(),
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Answered,
    Refused,
    Nothing,
    Error,
}
/// Explicit job/request ownership replaces async-local and unbounded loose storage (attempts.ts:14-47).
#[derive(Default, Debug)]
pub struct Attempts {
    entries: Vec<(Attempt, Option<String>, i64, bool)>,
}
impl Attempts {
    pub fn note(&mut self, attempt: Attempt, company: Option<&str>, at_ms: i64) {
        self.entries
            .push((attempt, company.map(str::to_owned), at_ms, false));
    }
    pub fn all(&self) -> Vec<Attempt> {
        self.entries.iter().map(|e| e.0.clone()).collect()
    }
    /// Each matching row is assigned to at most one charge (attempts.ts:37-47).
    pub fn claim(&mut self, company: &str, since_ms: i64) -> Vec<Attempt> {
        self.entries
            .iter_mut()
            .filter_map(|(a, c, at, claimed)| {
                if !*claimed
                    && c.as_deref().is_none_or(|c| c == company)
                    && *at >= since_ms.saturating_sub(1000)
                {
                    *claimed = true;
                    Some(a.clone())
                } else {
                    None
                }
            })
            .collect()
    }
}
/// Endpoint description replacing attempts.ts:58-65.
pub fn what_of(endpoint: &str) -> String {
    let e = endpoint.to_lowercase();
    for (needles, label) in [
        (&["keywords.ideas", "related"][..], "related searches"),
        (&["keywords.volume", "keywordsinfo"][..], "search volumes"),
        (&["ranked_keywords", "domain.keywords"][..], "rankings"),
        (&["ai-judge", "decide"][..], "fit check"),
    ] {
        if needles.iter().any(|n| e.contains(n)) {
            return label.into();
        }
    }
    let s = e
        .split('.')
        .skip(1)
        .filter(|p| !["google", "treg"].contains(p))
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['_', '-'], " ");
    if s.is_empty() { "data".into() } else { s }
}
/// Folded history row replacing attempts.ts:11-12,69-76.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Step {
    #[serde(flatten)]
    pub attempt: Attempt,
    pub calls: usize,
}
pub fn steps(attempts: &[Attempt]) -> Vec<Step> {
    let mut out: Vec<Step> = Vec::new();
    for a in attempts {
        if let Some(s) = out.iter_mut().find(|s| {
            s.attempt.provider == a.provider
                && s.attempt.what == a.what
                && s.attempt.outcome == a.outcome
        }) {
            s.calls += 1;
            s.attempt.usd = ((s.attempt.usd + a.usd) * 1e6).round() / 1e6;
            let n = s.attempt.rows.unwrap_or(0.) + a.rows.unwrap_or(0.);
            s.attempt.rows = if n == 0. { None } else { Some(n) };
        } else {
            let mut a = a.clone();
            a.usd = (a.usd * 1e6).round() / 1e6;
            out.push(Step {
                attempt: a,
                calls: 1,
            });
        }
    }
    out
}
/// Capacity/fallback explanation replacing attempts.ts:79-84.
pub fn backup_line(st: &[Step]) -> Option<String> {
    let mut refused = Vec::new();
    let mut answered = Vec::new();
    for s in st {
        if s.attempt.outcome == Outcome::Refused && !refused.contains(&s.attempt.provider) {
            refused.push(s.attempt.provider.clone());
        }
    }
    if refused.is_empty() {
        return None;
    }
    for s in st {
        if s.attempt.outcome == Outcome::Answered
            && !refused.contains(&s.attempt.provider)
            && !answered.contains(&s.attempt.provider)
        {
            answered.push(s.attempt.provider.clone());
        }
    }
    fn list(xs: &[String]) -> String {
        match xs.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => xs.join(""),
        }
    }
    Some(format!(
        "{} {} out of capacity{}",
        list(&refused),
        if refused.len() == 1 { "was" } else { "were" },
        if answered.is_empty() {
            String::new()
        } else {
            format!("; {} answered", list(&answered))
        }
    ))
}
