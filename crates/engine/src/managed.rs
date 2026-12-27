//! The judge, web research and the research report on live data (Node `engine/ai.ts` `judge` / `research`,
//! `engine/research-report.ts`), through the data gateway. With no gateway (mock data) each gives the deterministic
//! stand-in, as Node's `isMock()` branches do.
use crate::research_report::mock_report;
use crate::{registry::h, text};
use chrono::{DateTime, Utc};
use gtm_ai::judgments::{self as J, Context, JudgeResult, ManagedRequest, ManagedResponse};
use gtm_providers::{Attempts, CallOptions, Providers};
use serde_json::{Value, json};

/// The most one judgment request may cost.
pub const JUDGE_MAX_USD: f64 = 0.01;
/// The most one web-research request may cost.
pub const RESEARCH_MAX_USD: f64 = 0.05;

/// One managed call: the gateway's status, body and cost.
pub async fn send(p: &Providers, r: ManagedRequest) -> Result<ManagedResponse, gtm_ai::Error> {
    let mut o = CallOptions::new(r.workspace_id, r.idempotency_key);
    // The most one request may cost (the spending guard holds it before it is sent): a judgment is a
    // fraction of a cent, a web answer a few cents.
    o.max_cost_usd = Some(if r.endpoint.contains("judge") {
        JUDGE_MAX_USD
    } else {
        RESEARCH_MAX_USD
    });
    let mut attempts = Attempts::default();
    let at = Utc::now().timestamp_millis();
    match p.call(r.endpoint, &r.body, &o, &mut attempts, at).await {
        Ok(x) => Ok(ManagedResponse {
            status: if x.treg_error && x.status < 400 {
                502
            } else {
                x.status
            },
            body: x.body,
            cost_usd: x.cost_usd,
        }),
        Err(e) => Err(gtm_ai::Error::new(e.0)),
    }
}

/// Node `judge`: the fit probability, a reason and keep / drop / review.
pub async fn judge(
    p: Option<&Providers>,
    question: &str,
    context: &Context,
    above: f64,
    below: f64,
    workspace: &str,
) -> Result<JudgeResult, gtm_ai::Error> {
    let Some(p) = p else {
        return Ok(J::mock_judge(question, context, above, below));
    };
    let r = send(p, J::judge_request(question, context, workspace)).await?;
    J::parse_judge(r.status, &r.body, r.cost_usd, above, below)
}

/// Node `research`: an answer to a question from the web, with citations and its cost.
pub async fn research(
    p: Option<&Providers>,
    question: &str,
    fields: Option<&Context>,
    workspace: &str,
) -> Result<Value, gtm_ai::Error> {
    let Some(p) = p else {
        return Ok(J::mock_research(question, fields));
    };
    let r = send(p, J::research_request(question, fields, workspace)).await?;
    J::parse_research(r.status, &r.body, r.cost_usd)
}

fn src_words(s: &str) -> Option<&'static str> {
    Some(match s {
        "site" => "their own website",
        "linkedin" => "their LinkedIn company page",
        "jobs" => "their job posts",
        "news" => "news coverage",
        "reviews" => "customer and employee reviews",
        "ads" => "ads they run",
        _ => return None,
    })
}
const DEFAULT_SOURCES: [&str; 4] = ["site", "linkedin", "jobs", "news"];

fn fact(x: &Value) -> Value {
    let t = if x.is_object() { &x["text"] } else { x };
    let t = if t.is_null() { String::new() } else { text(t) };
    let t = t.trim();
    let mut f = json!({ "text": if t.is_empty() { "Not found" } else { t } });
    if x.is_object() && !x["source"].is_null() && x["source"] != "" {
        f["source"] = json!(text(&x["source"]));
    }
    f
}
fn normalise(a: &Value, length: &str, checks: &[String], citations: Value) -> Value {
    let got: Vec<Value> = a["checks"].as_array().cloned().unwrap_or_default();
    let signals: Vec<Value> = a["signals"]
        .as_array()
        .into_iter()
        .flatten()
        .take(8)
        .map(|s| {
            let mut f = fact(s);
            if s["hiring"].as_bool() == Some(true) || (s["hiring"].is_string() && s["hiring"] != "")
            {
                f["hiring"] = json!(true);
            }
            // When it happened, when the source says (YYYY-MM-DD): only recent facts become ABM findings.
            let date = match &s["date"] {
                Value::String(d) => d.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            if date.len() >= 10
                && date.is_char_boundary(10)
                && chrono::NaiveDate::parse_from_str(&date[..10], "%Y-%m-%d").is_ok()
            {
                f["date"] = json!(date[..10]);
            }
            f
        })
        .collect();
    let checks: Vec<Value> = checks
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let x = got
                .iter()
                .find(|y| y["q"].as_str().is_some_and(|s| s.trim() == q))
                .or_else(|| got.get(i))
                .cloned()
                .unwrap_or(Value::Null);
            let ans = if x["answer"].is_null() { String::new() } else { text(&x["answer"]).to_lowercase() };
            let mut c = json!({ "q": q, "answer": if ans == "yes" || ans == "no" { ans.as_str() } else { "can't tell" } });
            if !x["source"].is_null() && x["source"] != "" {
                c["source"] = json!(text(&x["source"]));
            }
            c
        })
        .collect();
    let summary = if a["summary"].is_null() {
        String::new()
    } else {
        text(&a["summary"]).trim().to_owned()
    };
    json!({ "length": length, "summary": summary, "business": fact(&a["business"]), "motion": fact(&a["motion"]),
        "gaps": fact(&a["gaps"]), "signals": signals, "checks": checks, "citations": citations })
}

/// Node `researchReport`: one web research pass per company (the four sections, a source on every fact, the
/// customer's yes/no questions). `opts`: `length` short | full, `sources`, `checks`. One report a day per company.
pub async fn research_report(
    p: Option<&Providers>,
    company: &str,
    domain: &str,
    opts: &Value,
    workspace: &str,
    now: DateTime<Utc>,
) -> Result<(Value, f64), gtm_ai::Error> {
    let Some(p) = p else {
        return Ok(mock_report(company, domain, opts, now));
    };
    let length = if opts["length"] == "short" {
        "short"
    } else {
        "full"
    };
    let checks: Vec<String> = opts["checks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| text(c).trim().to_owned())
        .filter(|c| !c.is_empty())
        .take(3)
        .collect();
    let asked: Vec<String> = opts["sources"]
        .as_array()
        .filter(|a| !a.is_empty())
        .map(|a| a.iter().map(text).collect())
        .unwrap_or_else(|| DEFAULT_SOURCES.iter().map(|s| (*s).to_owned()).collect());
    let sources: Vec<&str> = asked.iter().filter_map(|s| src_words(s)).collect();
    let company = if company.is_empty() { domain } else { company };
    let fact_schema = |d: &str| json!({ "type": "object", "description": d, "properties": { "text": { "type": "string" }, "source": { "type": "string", "description": "The URL this fact comes from" } }, "required": ["text"] });
    let mut props = json!({
        "summary": { "type": "string", "description": "Two sentences: who they are, and the one thing that matters most right now" },
        "business": fact_schema("What they sell, and to whom"),
        "motion": fact_schema("How they sell today: sales team size, channels, pricing model"),
        "signals": { "type": "array", "description": "Recent hiring, funding, launches, new offices or leadership changes, each with its date", "items": { "type": "object", "required": ["text"], "properties": { "text": { "type": "string" }, "source": { "type": "string", "description": "The URL this fact comes from" }, "date": { "type": "string", "description": "When it happened, YYYY-MM-DD; leave out when unknown" }, "hiring": { "type": "boolean", "description": "true only when the source is a job post" } } } },
        "gaps": fact_schema("Where they look thin or under strain"),
    });
    if !checks.is_empty() {
        props["checks"] = json!({ "type": "array", "items": { "type": "object", "required": ["q", "answer"], "properties": { "q": { "type": "string" }, "answer": { "type": "string", "enum": ["yes", "no", "can't tell"] }, "source": { "type": "string" } } } });
    }
    let schema = json!({ "type": "object", "required": ["summary", "business", "motion", "signals", "gaps"], "properties": props });
    let words = if length == "full" {
        "300 to 500 words in all"
    } else {
        "about 150 words in all"
    };
    let mut query = format!(
        "Research the company {company} ({domain}) for a B2B seller. Use {}. {words}. Facts only, each with the URL it comes from; leave out anything you can't source; give dates for recent events.",
        sources.join(", ")
    );
    if !checks.is_empty() {
        let qs: Vec<String> = checks
            .iter()
            .enumerate()
            .map(|(i, c)| format!("({}) {c}", i + 1))
            .collect();
        query.push_str(&format!(
            " Also answer each question yes, no or can't tell, with a source: {}",
            qs.join(" ")
        ));
    }
    let r = send(
        p,
        ManagedRequest {
            endpoint: "exa.web.answer",
            body: json!({ "query": query, "outputSchema": schema }),
            workspace_id: workspace.into(),
            idempotency_key: format!("report:{}:{}", h(&query), now.format("%Y-%m-%d")),
        },
    )
    .await?;
    let answer = r.body.get("answer").cloned();
    let Some(answer) = answer.filter(|_| r.status < 400) else {
        return Err(gtm_ai::Error::new(format!(
            "Research failed ({})",
            r.status
        )));
    };
    let a = match &answer {
        Value::String(s) => match s.find('{').zip(s.rfind('}')).filter(|(i, j)| i < j) {
            None => json!({}),
            Some((i, j)) => {
                serde_json::from_str::<Value>(&s[i..=j]).unwrap_or_else(|_| json!({ "summary": s }))
            }
        },
        other => other.clone(),
    };
    let citations: Vec<Value> = r.body["citations"]
        .as_array()
        .into_iter()
        .flatten()
        .take(10)
        .map(|c| {
            let url = text(&c["url"]);
            let title = if c["title"].is_null() {
                url.clone()
            } else {
                text(&c["title"])
            };
            json!({ "title": title, "url": url })
        })
        .collect();
    Ok((normalise(&a, length, &checks, json!(citations)), r.cost_usd))
}
