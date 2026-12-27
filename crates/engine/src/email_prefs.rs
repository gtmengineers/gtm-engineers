//! Email finding providers and each workspace's email settings, as the cell runner uses them (Node
//! `pipeline/outbound/providers.ts`). The settings screens keep their own JSON form (`gtm_areas::outbound::wf`), built
//! on the same lists.

use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

pub struct Finder {
    pub key: &'static str,
    pub name: &'static str,
    /// Price per email found, USD.
    pub usd: f64,
    /// Found rate across all users.
    pub rate: f64,
    /// What the provider needs: name | linkedin | either.
    pub needs: &'static str,
}
const fn f(
    key: &'static str,
    name: &'static str,
    usd: f64,
    rate: f64,
    needs: &'static str,
) -> Finder {
    Finder {
        key,
        name,
        usd,
        rate,
        needs,
    }
}
pub const FINDERS: &[Finder] = &[
    f("blitzapi", "Blitz", 0.000495, 0.42, "linkedin"),
    f("quickenrich", "QuickEnrich", 0.004834, 0.29, "either"),
    f("trykitt", "Kitt", 0.005, 0.32, "name"),
    f("leadocean", "LeadOcean", 0.005, 0.04, "linkedin"),
    f("aiark", "AI Ark", 0.005267, 0.19, "linkedin"),
    f("enrow", "Enrow", 0.0087, 0.14, "either"),
    f("tomba", "Tomba", 0.0089, 0.18, "either"),
    f("moltsets", "Moltsets", 0.01, 0.07, "name"),
    f("dropleads", "Dropleads", 0.018, 0.24, "name"),
    f("findymail", "Findymail", 0.0198, 0.14, "either"),
    f("limadata", "LimaData", 0.02, 0.23, "either"),
    f("anymailfinder", "Anymail Finder", 0.02, 0.08, "either"),
    f("prospeo", "Prospeo", 0.0245, 0.09, "either"),
    f("hunter", "Hunter", 0.0245, 0.08, "name"),
    f("leadsforge", "Leadsforge", 0.0245, 0.06, "either"),
    f("leadmagic", "LeadMagic", 0.025, 0.03, "name"),
    f("dropcontact", "Dropcontact", 0.034, 0.13, "either"),
    f("fiber-ai", "Fiber AI", 0.04, 0.19, "linkedin"),
    f("wiza", "Wiza", 0.075, 0.06, "either"),
    f("aviato", "Aviato", 0.08, 0.16, "linkedin"),
    f("contactout", "ContactOut", 0.15, 0.25, "linkedin"),
    f("sixtyfour", "Sixtyfour", 0.15, 0.16, "either"),
];

pub struct Verifier {
    pub key: &'static str,
    pub name: &'static str,
    pub usd: f64,
    pub note: Option<&'static str>,
}
const fn v(
    key: &'static str,
    name: &'static str,
    usd: f64,
    note: Option<&'static str>,
) -> Verifier {
    Verifier {
        key,
        name,
        usd,
        note,
    }
}
pub const VERIFIERS: &[Verifier] = &[
    v(
        "millionverifier",
        "MillionVerifier",
        0.00178,
        Some("Default"),
    ),
    v("trykitt", "Kitt", 0.0015, None),
    v("dropleads", "Dropleads", 0.0018, None),
    v("enrow", "Enrow", 0.002175, None),
    v(
        "bounceban",
        "BounceBan",
        0.004,
        Some("Strong on catch-all domains"),
    ),
    v("anymailfinder", "Anymail Finder", 0.004, None),
    v("leadmagic", "LeadMagic", 0.00625, None),
    v("zerobounce", "ZeroBounce", 0.0138, None),
];
/// Checks a catch-all address a second way; only runs when the verifier says "accepts all mail".
pub const CATCH_ALL_KEY: &str = "filtrat";
pub const CATCH_ALL_NAME: &str = "Filtrat";
pub const CATCH_ALL_USD: f64 = 0.00125;

/// A workspace's email settings (Node `normalisePrefs`), the parts a run uses.
#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    pub custom: bool,
    /// Every known finder in the customer's order, with its switch (a removed one is off).
    pub finders: Vec<(&'static str, bool)>,
    pub verifier: &'static str,
    pub catch_all: bool,
    pub drop_role: bool,
    pub drop_free: bool,
    pub cap_usd: f64,
}

fn flag(v: &Value, d: bool) -> bool {
    match v {
        Value::Null => d,
        Value::Bool(b) => *b,
        // `p?.x ?? d`: any other value is used as is, and read for truthiness.
        other => crate::template::is_truthy(other),
    }
}
fn number(v: &Value, d: f64) -> f64 {
    match v {
        Value::Null => d,
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::String(s) if s.trim().is_empty() => 0.,
        Value::String(s) => s.trim().parse().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

impl Prefs {
    /// Gaps filled (a provider added later lands at the end, on), unknown keys dropped.
    pub fn from_value(p: &Value) -> Self {
        let mut finders: Vec<(&'static str, bool)> = vec![];
        for x in p["finders"].as_array().into_iter().flatten() {
            if let Some(f) = FINDERS.iter().find(|f| x["key"] == f.key)
                && !finders.iter().any(|(k, _)| *k == f.key)
            {
                let on = crate::template::is_truthy(&x["on"])
                    && !crate::template::is_truthy(&x["removed"]);
                finders.push((f.key, on));
            }
        }
        for f in FINDERS {
            if !finders.iter().any(|(k, _)| *k == f.key) {
                finders.push((f.key, true));
            }
        }
        let verifier = VERIFIERS
            .iter()
            .find(|v| p["verifier"] == v.key)
            .map_or("millionverifier", |v| v.key);
        let cap = number(&p["cap_usd"], 0.06);
        Prefs {
            custom: p["mode"] == "custom",
            finders,
            verifier,
            catch_all: flag(&p["catch_all"], true),
            drop_role: flag(&p["drop_role"], true),
            drop_free: flag(&p["drop_free"], true),
            cap_usd: if cap.is_finite() {
                cap.clamp(0.005, 1.)
            } else {
                0.06
            },
        }
    }
    /// Node `customOrder`: switched-on finders in order, only the ones this contact's data can feed.
    pub fn custom_order(&self, linkedin: bool, name: bool) -> Vec<&'static str> {
        self.finders
            .iter()
            .filter(|(_, on)| *on)
            .filter_map(|(k, _)| FINDERS.iter().find(|f| f.key == *k))
            .filter(|f| match f.needs {
                "either" => linkedin || name,
                "linkedin" => linkedin,
                _ => name,
            })
            .map(|f| f.key)
            .collect()
    }
}

/// The stored settings for an agent, unnormalised: Outbound's live in `outbound_waterfall`, ABM keeps its own.
pub async fn stored(db: &mut PgConnection, ws: Uuid, agent: &str) -> Result<Value, sqlx::Error> {
    let row: Option<Value> = if agent == "abm" {
        sqlx::query_scalar("select prefs from waterfall_prefs where workspace_id = $1 and agent = 'abm' and type = 'email'")
            .bind(ws)
            .fetch_optional(db)
            .await?
    } else {
        sqlx::query_scalar("select prefs from outbound_waterfall where workspace_id = $1")
            .bind(ws)
            .fetch_optional(db)
            .await?
    };
    Ok(row.unwrap_or(Value::Null))
}

/// Role addresses (when the verifier doesn't flag them itself).
pub fn role_address(email: &str) -> bool {
    const ROLE: &[&str] = &[
        "info",
        "sales",
        "support",
        "hello",
        "contact",
        "admin",
        "office",
        "team",
        "marketing",
        "hr",
        "jobs",
        "careers",
        "billing",
        "accounts",
        "enquiries",
        "inquiries",
        "noreply",
        "no-reply",
        "help",
    ];
    email
        .split_once('@')
        .is_some_and(|(local, _)| ROLE.contains(&local))
}
/// Free mail domains.
pub fn free_mail(domain: &str) -> bool {
    [
        "gmail.com",
        "googlemail.com",
        "yahoo.com",
        "hotmail.com",
        "outlook.com",
        "live.com",
        "icloud.com",
        "me.com",
        "aol.com",
        "proton.me",
        "protonmail.com",
        "gmx.com",
        "zoho.com",
        "yandex.com",
        "mail.com",
    ]
    .contains(&domain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_and_order() {
        let p = Prefs::from_value(&Value::Null);
        assert!(!p.custom && p.catch_all && p.drop_role && p.drop_free);
        assert_eq!(p.verifier, "millionverifier");
        assert!((p.cap_usd - 0.06).abs() < 1e-9);
        assert_eq!(p.finders.len(), FINDERS.len());
        let p = Prefs::from_value(&json!({
            "mode": "custom", "verifier": "enrow", "cap_usd": 5, "catch_all": false,
            "finders": [{"key": "hunter", "on": true}, {"key": "nope", "on": true}, {"key": "blitzapi", "on": true, "removed": true}]
        }));
        assert!(p.custom && !p.catch_all);
        assert_eq!(p.verifier, "enrow");
        assert!((p.cap_usd - 1.).abs() < 1e-9);
        assert_eq!(p.finders[0], ("hunter", true));
        assert_eq!(p.finders[1], ("blitzapi", false));
        // Name only: name and either finders, in the customer's order, the removed one left out.
        let order = p.custom_order(false, true);
        assert_eq!(order[0], "hunter");
        assert!(!order.contains(&"blitzapi") && !order.contains(&"aiark"));
        assert!(order.contains(&"quickenrich"));
    }

    #[test]
    fn role_and_free() {
        assert!(role_address("sales@acme.com") && role_address("no-reply@acme.com"));
        assert!(!role_address("marcus@acme.com") && !role_address("salesy@acme.com"));
        assert!(free_mail("gmail.com") && !free_mail("acme.com"));
    }
}
