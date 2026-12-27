//! Which of the customer's tools a play needs (sequencer, Slack, CRM), read from its steps, and whether each is
//! connected (Node `outbound/needs.ts`). Required ones block publishing and turning a play on; a test run still works.

use super::Result;
use super::settings::{app_label, is_connected};
use serde_json::{Value, json};
use sqlx::PgPool;

#[derive(Debug, Clone)]
pub struct Need {
    pub app: String,
    pub name: String,
    pub why: String,
    pub required: bool,
    pub connected: bool,
}
impl Need {
    pub fn json(&self) -> Value {
        json!({ "app": self.app, "name": self.name, "why": self.why, "required": self.required, "connected": self.connected })
    }
}

fn why_of(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "sequencer" => "Sends the messages you approve",
        "slack" => "Posts the leads it flags",
        "crm" => "Updates the records it changes",
        _ => return None,
    })
}

/// The tools a play's steps use, plus the CRM check that skips existing customers when no CRM step is in use.
pub async fn play_needs(db: &PgPool, ws: &str, spec: &Value) -> Result<Vec<Need>> {
    let mut out: Vec<Need> = vec![];
    let mut set = |n: Need| match out.iter_mut().find(|x| x.app == n.app) {
        Some(x) => *x = n,
        None => out.push(n),
    };
    for d in spec["destinations"].as_array().into_iter().flatten() {
        let kind = d["type"].as_str().unwrap_or("");
        let app = match d["config"]["app"].as_str() {
            Some(a) => a.to_lowercase(),
            None if !d["config"]["app"].is_null() => super::s(&d["config"]["app"]).to_lowercase(),
            None => {
                if kind == "slack" {
                    "slack".into()
                } else {
                    String::new()
                }
            }
        };
        let Some(label) = app_label(&app) else {
            continue;
        };
        if kind == "webhook" {
            continue;
        }
        let Some(why) = why_of(kind) else { continue };
        let channel = &d["config"]["channel"];
        let why = if kind == "slack" && crate::toolkit::js::truthy(channel) {
            format!("Posts to {}", super::s(channel))
        } else {
            why.into()
        };
        set(Need {
            app,
            name: label.into(),
            why,
            required: true,
            connected: false,
        });
    }
    for c in spec["columns"].as_array().into_iter().flatten() {
        let action = c["config"]["action"].as_str().unwrap_or("");
        if c["kind"] != "action" || !matches!(action, "crm" | "slack") {
            continue;
        }
        let app = if action == "slack" {
            "slack".to_owned()
        } else if c["config"]["app"].is_null() {
            "hubspot".into()
        } else {
            super::s(&c["config"]["app"])
        };
        let Some(label) = app_label(&app) else {
            continue;
        };
        if out.iter().any(|n| n.app == app) {
            continue;
        }
        let why = if action == "slack" {
            format!(
                "Posts to {}",
                if c["config"]["channel"].is_null() {
                    "Slack".into()
                } else {
                    super::s(&c["config"]["channel"])
                }
            )
        } else {
            why_of("crm").unwrap_or_default().into()
        };
        out.push(Need {
            app,
            name: label.into(),
            why,
            required: true,
            connected: false,
        });
    }
    for n in out.iter_mut() {
        n.connected = is_connected(db, ws, &n.app).await?;
    }
    if !out
        .iter()
        .any(|n| n.app == "hubspot" || n.app == "salesforce")
    {
        let hs = is_connected(db, ws, "hubspot").await?;
        let sf = is_connected(db, ws, "salesforce").await?;
        let app = if sf && !hs { "salesforce" } else { "hubspot" };
        out.push(Need {
            app: app.into(),
            name: if hs || sf {
                app_label(app).unwrap_or_default().into()
            } else {
                "HubSpot or Salesforce".into()
            },
            why: "Skips companies that are already your customers".into(),
            required: false,
            connected: hs || sf,
        });
    }
    Ok(out)
}

/// "Sends the messages you approve" → "send the messages you approve".
fn to_verb(why: &str) -> String {
    let mut c = why.chars();
    let first = c
        .next()
        .map(|f| f.to_lowercase().collect::<String>())
        .unwrap_or_default();
    let rest = c.as_str();
    // `.replace(/^(\w+?)s\b/, "$1")` on what follows the first letter.
    let w: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    let rest = if !w.is_empty() && w.ends_with('s') && w.len() > 1 {
        format!("{}{}", &w[..w.len() - 1], &rest[w.len()..])
    } else {
        rest.to_owned()
    };
    first + &rest
}

/// The required tools still missing.
pub fn missing(needs: &[Need]) -> Vec<&Need> {
    needs
        .iter()
        .filter(|n| n.required && !n.connected)
        .collect()
}

pub fn missing_message(needs: &[Need]) -> Option<String> {
    let m = missing(needs);
    if m.is_empty() {
        return None;
    }
    let names = m
        .iter()
        .map(|n| n.name.as_str())
        .collect::<Vec<_>>()
        .join(" and ");
    Some(format!(
        "Connect {names} first: this play {} to {}. A test run still works; nothing is sent.",
        if m.len() > 1 { "uses them" } else { "uses it" },
        m.iter()
            .map(|n| to_verb(&n.why))
            .collect::<Vec<_>>()
            .join(" and ")
    ))
}

/// Before creating a play from a template: the tools its answers will need, read from the questions it asks.
pub fn template_needs(fields: &[&str]) -> Vec<&'static str> {
    let has = |f: &str| fields.contains(&f);
    [
        has("send").then_some("Smartlead or Instantly"),
        has("slack").then_some("Slack"),
        has("crm").then_some("HubSpot or Salesforce"),
    ]
    .into_iter()
    .flatten()
    .collect()
}
