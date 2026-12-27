//! Which agent each MCP tool belongs to, and whether the person behind an outside AI may call it (the app's
//! `pipeline/agent-access/tool-access.ts`). The token's scope is only the ceiling: every call also needs the person's
//! own level on that tool's agent, read at the call (view to look, edit to change), as the app's guard does.

use serde_json::Value;

/// Every agent a company can have switched on.
pub const ALL_AGENTS: [&str; 8] = [
    "search",
    "social",
    "newsletter",
    "outbound",
    "creatives",
    "pr",
    "abm",
    "ads",
];

/// The person behind a sign-in or a key's maker, as a member right now.
#[derive(Debug, Clone)]
pub struct Who {
    pub email: String,
    /// owner | admin | member
    pub role: String,
    /// Per-agent levels for a member: { "search": "view", … }.
    pub access: Value,
    /// The company's switched-on agents.
    pub agents: Vec<String>,
}

fn rank(level: &str) -> u8 {
    match level {
        "view" => 1,
        "edit" => 2,
        "approve" => 3,
        _ => 0,
    }
}

impl Who {
    /// The person's level on one agent (owners and admins approve everything).
    fn level_on(&self, agent: &str) -> u8 {
        if self.role != "member" {
            return 3;
        }
        rank(self.access[agent].as_str().unwrap_or("none"))
    }
}

const OUTBOUND: &[&str] = &[
    "list_tables",
    "create_table",
    "describe_table",
    "set_brief",
    "list_operations",
    "search_companies",
    "add_rows",
    "add_column",
    "update_column",
    "delete_column",
    "run_columns",
    "delete_rows",
    "get_run",
    "query_rows",
    "list_play_templates",
    "create_play",
    "set_play_inputs",
    "describe_play",
    "list_plays",
    "update_play_steps",
    "test_play",
    "list_segments",
    "query_audience",
    "get_play_run",
    "trash_table",
    "restore_table",
    "pause_play",
];

/// The agent a tool works in, or None for company-wide tools (status, company, review list, warehouse, data tools,
/// skills).
pub fn agent_of_tool(name: &str) -> Option<&'static str> {
    if OUTBOUND.contains(&name) {
        return Some("outbound");
    }
    let p = |x: &str| name.starts_with(x);
    if p("search_") || p("competitors_") {
        Some("search")
    } else if p("social_") {
        Some("social")
    } else if p("newsletter_") {
        Some("newsletter")
    } else if p("abm_") {
        Some("abm")
    } else if p("pr_") {
        Some("pr")
    } else if p("meta_") || p("media_buyer_") || name == "ads_what_won" {
        Some("ads")
    } else if p("ad_") || p("creative_") || p("creatives_") || p("presenter") {
        Some("creatives")
    } else {
        None
    }
}

/// Why this person can't call this tool, or None when they can.
pub fn tool_refusal(m: &Who, tool: &str, writes: bool) -> Option<String> {
    let need = if writes { 2 } else { 1 };
    let Some(agent) = agent_of_tool(tool) else {
        // Company-wide: any member may look; changing something needs edit somewhere.
        if !writes || m.role != "member" {
            return None;
        }
        let any_edit = m
            .access
            .as_object()
            .is_some_and(|o| o.values().any(|v| rank(v.as_str().unwrap_or("")) >= 2));
        return (!any_edit).then(|| "You need edit access for this".to_owned());
    };
    // ABM is a section of Outbound: either one switched on and either grant counts.
    let fold = agent == "abm" || agent == "outbound";
    let has = |a: &str| m.agents.iter().any(|x| x == a);
    let on = has(agent) || (fold && (has("abm") || has("outbound")));
    if !on {
        return Some("Locked · Ask your GTM Engineers contact".into());
    }
    let level = if fold {
        m.level_on("abm").max(m.level_on("outbound"))
    } else {
        m.level_on(agent)
    };
    if level < need {
        return Some(if need == 1 {
            format!("You don't have access to {agent}")
        } else {
            format!("You need edit access on {agent} for this")
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn who(role: &str, access: Value, agents: &[&str]) -> Who {
        Who {
            email: "a@b.co".into(),
            role: role.into(),
            access,
            agents: agents.iter().map(|a| (*a).to_owned()).collect(),
        }
    }

    #[test]
    fn levels_per_agent() {
        let viewer = who("member", json!({ "search": "view" }), &ALL_AGENTS);
        assert_eq!(tool_refusal(&viewer, "search_keywords", false), None);
        assert_eq!(
            tool_refusal(&viewer, "search_keywords", true).as_deref(),
            Some("You need edit access on search for this")
        );
        assert_eq!(
            tool_refusal(&viewer, "social_posts", false).as_deref(),
            Some("You don't have access to social")
        );
        assert_eq!(
            tool_refusal(&viewer, "company_status", true).as_deref(),
            Some("You need edit access for this")
        );
        let owner = who("owner", json!({}), &["search"]);
        assert_eq!(
            tool_refusal(&owner, "pr_pitches", false).as_deref(),
            Some("Locked · Ask your GTM Engineers contact")
        );
        // ABM folds into Outbound: an Outbound grant opens ABM tools.
        let out = who("member", json!({ "outbound": "edit" }), &["outbound"]);
        assert_eq!(tool_refusal(&out, "abm_accounts", true), None);
    }
}
