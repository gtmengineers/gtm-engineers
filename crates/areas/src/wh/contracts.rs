//! The warehouse's written promises (Node `pipeline/wh/contracts.ts`): one contract per final table in `wh_mart`:
//! what one row is, its key, every column (type, required, allowed values, where it points), how fresh, who reads it.
//! The contracts themselves are Node's own list, copied once as data (`contracts.json`, from vectors/gen-wh.mts);
//! [`odcs`] writes one as ODCS v3.2 YAML exactly as Node does.

use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Debug, Clone, Deserialize)]
pub struct Col {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default, rename = "enum")]
    pub allowed: Option<Vec<String>>,
    #[serde(default)]
    pub fk: Option<String>,
    #[serde(default)]
    pub pii: bool,
    #[serde(default)]
    pub desc: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Test {
    pub name: String,
    pub sql: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contract {
    pub table: String,
    pub schema: String,
    /// dim | fct | agg | seed | helper
    pub kind: String,
    pub grain: String,
    pub key: Vec<String>,
    pub tenant: bool,
    #[serde(default)]
    pub freshness: Option<String>,
    #[serde(default)]
    pub retention: Option<String>,
    pub read_by: Vec<String>,
    pub columns: Vec<Col>,
    #[serde(default)]
    pub tests: Vec<Test>,
}

pub static CONTRACTS: LazyLock<Vec<Contract>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("contracts.json")).expect("warehouse contracts")
});

/// The contracts of the tables this app added (posts, bookings, sessions, signals…), after Fivetran's names. Kept apart
/// from the list above, which is checked word for word against Node's; these are checked against the database itself.
pub static SHARED: LazyLock<Vec<Contract>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("contracts_shared.json")).expect("shared contracts")
});

fn logical(t: &str) -> &'static str {
    match t {
        "uuid" | "text" | "character" => "string",
        "text[]" => "array",
        "date" => "date",
        "timestamptz" => "timestamp",
        "boolean" => "boolean",
        "integer" | "smallint" | "bigint" => "integer",
        "numeric" => "number",
        "jsonb" => "object",
        _ => "string",
    }
}

/// A YAML scalar: plain when safe, else JSON-quoted.
fn y(s: &str) -> String {
    let plain = !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.:/ -".contains(c))
        && !["true", "false", "null", "yes", "no"].contains(&s.to_lowercase().as_str())
        && !s.starts_with(|c: char| c.is_ascii_digit());
    if plain {
        s.to_owned()
    } else {
        serde_json::Value::String(s.to_owned()).to_string()
    }
}

/// One contract as ODCS v3.2 YAML.
pub fn odcs(t: &Contract) -> String {
    let mut l: Vec<String> = vec![
        "apiVersion: v3.2.0".into(),
        "kind: DataContract".into(),
        format!("id: gtm-warehouse-{}", t.table),
        format!("name: {}", t.table),
        "version: 1.0.0".into(),
        "status: active".into(),
        "domain: gtm-warehouse".into(),
        "description:".into(),
        format!("  purpose: {}", y(&format!("One row is {}.", t.grain))),
        format!(
            "  usage: {}",
            y(&format!("Read by {}.", t.read_by.join(", ")))
        ),
        "servers:".into(),
        "  - server: app-postgres".into(),
        "    type: postgres".into(),
        format!("    schema: {}", t.schema),
        "schema:".into(),
        format!("  - name: {}", t.table),
        format!("    physicalName: {}.{}", t.schema, t.table),
        "    physicalType: view".into(),
        format!("    businessName: {}", y(&t.grain)),
        "    properties:".into(),
    ];
    for c in &t.columns {
        l.push(format!("      - name: {}", c.name));
        l.push(format!("        logicalType: {}", logical(&c.kind)));
        l.push(format!(
            "        physicalType: {}",
            if c.kind == "character" {
                "char"
            } else {
                &c.kind
            }
        ));
        if c.required {
            l.push("        required: true".into());
        }
        if let Some(pk) = t.key.iter().position(|k| *k == c.name) {
            l.push("        primaryKey: true".into());
            l.push(format!("        primaryKeyPosition: {}", pk + 1));
        }
        if c.pii {
            l.push("        classification: restricted".into());
        }
        if let Some(d) = &c.desc {
            l.push(format!("        description: {}", y(d)));
        }
        if let Some(e) = &c.allowed {
            l.push("        logicalTypeOptions:".into());
            l.push(format!(
                "          enum: [{}]",
                e.iter().map(|x| y(x)).collect::<Vec<_>>().join(", ")
            ));
        }
        if let Some(fk) = &c.fk {
            l.push("        relationships:".into());
            l.push("          - type: foreignKey".into());
            l.push(format!("            to: {fk}"));
        }
    }
    l.extend([
        "    quality:".into(),
        "      - metric: duplicateValues".into(),
        "        arguments:".into(),
        format!("          properties: [{}]", t.key.join(", ")),
        "        mustBe: 0".into(),
        "        severity: error".into(),
    ]);
    for x in &t.tests {
        l.extend([
            "      - type: sql".into(),
            format!("        description: {}", y(&x.name)),
            format!("        query: {}", y(&x.sql)),
            "        mustBe: 0".into(),
            "        severity: error".into(),
        ]);
    }
    if t.freshness.is_some() || t.retention.is_some() {
        l.push("slaProperties:".into());
        if let Some(f) = &t.freshness {
            l.push("  - property: latency".into());
            l.push(format!("    value: {}", y(f)));
        }
        if let Some(r) = &t.retention {
            l.push("  - property: retention".into());
            l.push(format!("    value: {}", y(r)));
        }
    }
    l.extend([
        "team:".into(),
        "  name: warehouse".into(),
        "  members:".into(),
        "    - username: warehouse-developer".into(),
        "      role: owner".into(),
        "    - username: product-owner".into(),
        "      role: approver".into(),
        "roles:".into(),
        "  - role: wh_reader".into(),
        "    access: read".into(),
        format!(
            "    description: {}",
            y(if t.tenant {
                "Agents, Ask AI, AI CMO, Results. Sees only its own company_id."
            } else {
                "Shared data, the same for every company."
            })
        ),
        "support:".into(),
        // The app names an internal note file here; a customer-facing contract
        // must never carry internal note paths, so Rust says "support".
        "  - channel: support".into(),
        "    tool: other".into(),
        "tags: [marketing, gtm-warehouse]".into(),
        String::new(),
    ]);
    l.join("\n")
}
