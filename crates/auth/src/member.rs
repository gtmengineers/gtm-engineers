//! Membership and access. One guard replaces the three Node ways of asking "who is this and may they do
//! it" (`guard`, `requireMember`, `currentWorkspace` in `lib/auth.ts` and `pipeline/server.ts`; cleanup.md item 10).
//! Error texts and status codes are Node's exactly.
//!
//! Memberships are read fresh each time (one indexed query on `members.email`). Node cached them 15 s per process,
//! so a removed member kept access in the other process (cleanup.md item 8).

use crate::session::{Supabase, User, local_user};
use gtm_db::PgPool;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    None,
    View,
    Edit,
    Approve,
}

impl Access {
    fn parse(s: &str) -> Access {
        match s {
            "view" => Access::View,
            "edit" => Access::Edit,
            "approve" => Access::Approve,
            _ => Access::None,
        }
    }
    fn as_str(self) -> &'static str {
        match self {
            Access::None => "none",
            Access::View => "view",
            Access::Edit => "edit",
            Access::Approve => "approve",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Owner,
    Admin,
    Member,
}

#[derive(Debug, Clone)]
pub struct Member {
    pub user: User,
    pub company_id: String,
    pub role: Role,
    pub card: Option<String>,
    pub access: HashMap<String, Access>,
    pub company_name: String,
    /// The company's switched-on agents (hosted plans); None = every agent is open (your own install, the demo).
    pub agents: Option<Vec<String>>,
    /// GTM Engineers staff (ADMIN_EMAILS or the staff table): may look at locked agents.
    pub staff: bool,
}

impl Member {
    /// Owners and admins can do everything; members get what their access grants.
    pub fn level_on(&self, agent: &str) -> Access {
        if self.role != Role::Member {
            return Access::Approve;
        }
        self.access.get(agent).copied().unwrap_or(Access::None)
    }

    /// At least `need` on `agent`. ABM is a section of Outbound: either grant counts for both.
    pub fn require(&self, agent: &str, need: Access) -> Result<(), AuthError> {
        // Locked agents are locked for everyone in the company, owners too; staff can still look.
        let fold = agent == "abm" || agent == "outbound";
        if let Some(on) = &self.agents {
            let has = |a: &str| on.iter().any(|x| x == a);
            let open = has(agent) || (fold && (has("abm") || has("outbound")));
            if !open && !self.staff {
                return Err(AuthError::forbidden(
                    "Locked · Ask your GTM Engineers contact".into(),
                ));
            }
        }
        let have = if agent == "abm" || agent == "outbound" {
            self.level_on("abm").max(self.level_on("outbound"))
        } else {
            self.level_on(agent)
        };
        if have >= need {
            return Ok(());
        }
        Err(AuthError::forbidden(if need == Access::View {
            "You don't have access to this agent".into()
        } else {
            format!("You need {} access for this", need.as_str())
        }))
    }

    /// Plays are built by the company's owners and admins (never in local mode, as in Node).
    pub fn can_build_plays(&self, auth_on: bool) -> bool {
        auth_on && self.role != Role::Member
    }
}

/// The default level a route needs: view to read, edit to change.
pub fn default_need(method: &str) -> Access {
    if method == "GET" || method == "HEAD" {
        Access::View
    } else {
        Access::Edit
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthError {
    pub status: u16,
    pub message: String,
}

impl AuthError {
    pub fn sign_in() -> Self {
        AuthError {
            status: 401,
            message: "Sign in first".into(),
        }
    }
    pub fn forbidden(message: String) -> Self {
        AuthError {
            status: 403,
            message,
        }
    }
    /// The JSON body Node sends: `{"error": "..."}`.
    pub fn body(&self) -> String {
        serde_json::json!({ "error": self.message }).to_string()
    }
}

/// Sign-in on (a Supabase project) or off (one local owner in the first company).
pub enum Auth {
    Local {
        workspace_id: Option<String>,
    },
    /// Our own sign-in (AUTH_MODE=local): the `gtm_sid` session, roles from `memberships` (crate::own).
    Own,
    Supabase(Box<Supabase>),
}

pub const COMPANY_COOKIE: &str = "gtm_company";

/// The company picked in the switcher (`gtm_company` cookie), when it looks like a uuid.
pub fn chosen_company(cookie_header: &str) -> Option<String> {
    cookie_header
        .split(';')
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, _)| *k == COMPANY_COOKIE)
        .map(|(_, v)| v.to_owned())
        .filter(|v| v.len() == 36 && v.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
}

impl Auth {
    pub fn on(&self) -> bool {
        matches!(self, Auth::Supabase(_))
    }

    /// The signed-in person's membership (in `company_id`, else the switcher's pick, else their most recent company).
    /// Err is Node's 401/403 for nobody signed in / signed in but no approved company.
    pub async fn member(
        &self,
        db: &PgPool,
        cookie_header: &str,
        company_id: Option<&str>,
    ) -> Result<Member, AuthError> {
        let user = match self {
            Auth::Own => return own_member(db, cookie_header, company_id).await,
            Auth::Local { workspace_id } => {
                let ws = local_workspace(db, workspace_id.as_deref())
                    .await
                    .unwrap_or_else(|_| "local".into());
                return Ok(Member {
                    user: local_user(),
                    company_id: company_id.map_or(ws, str::to_owned),
                    role: Role::Owner,
                    card: None,
                    access: HashMap::new(),
                    company_name: "My company".into(),
                    agents: None,
                    staff: true,
                });
            }
            Auth::Supabase(sb) => sb
                .user(cookie_header)
                .await
                .ok_or_else(AuthError::sign_in)?,
        };
        let rows = memberships(db, &user.email)
            .await
            .map_err(|_| AuthError::sign_in())?;
        let pick = company_id
            .map(str::to_owned)
            .or_else(|| chosen_company(cookie_header));
        let row = match (company_id, pick) {
            (Some(id), _) => rows.into_iter().find(|r| r.workspace_id == id),
            (None, Some(p)) => {
                let i = rows.iter().position(|r| r.workspace_id == p).unwrap_or(0);
                rows.into_iter().nth(i)
            }
            (None, None) => rows.into_iter().next(),
        };
        let Some(r) = row else {
            return Err(AuthError::forbidden(
                "Your company hasn't been approved yet".into(),
            ));
        };
        Ok(Member {
            company_id: r.workspace_id,
            role: match r.role.as_str() {
                "owner" => Role::Owner,
                "admin" => Role::Admin,
                _ => Role::Member,
            },
            card: r.card,
            access: r
                .access
                .as_object()
                .map(|o| {
                    o.iter()
                        .map(|(k, v)| (k.clone(), Access::parse(v.as_str().unwrap_or(""))))
                        .collect()
                })
                .unwrap_or_default(),
            company_name: r.company_name.unwrap_or_default(),
            agents: Some(
                r.agents
                    .unwrap_or_else(|| ALL_AGENTS.iter().map(|a| (*a).to_owned()).collect()),
            ),
            staff: is_staff(db, &user.email).await,
            user,
        })
    }
}

/// Every agent a company can have.
const ALL_AGENTS: [&str; 8] = [
    "search",
    "social",
    "newsletter",
    "outbound",
    "creatives",
    "pr",
    "abm",
    "ads",
];

/// GTM Engineers staff: ADMIN_EMAILS first, then the `staff` table (a database error counts as no).
async fn is_staff(db: &PgPool, email: &str) -> bool {
    let e = email.trim().to_lowercase();
    let env = std::env::var("ADMIN_EMAILS").unwrap_or_default();
    if env.split(',').any(|x| x.trim().to_lowercase() == e) {
        return true;
    }
    sqlx::query_scalar::<_, i32>("select 1 from staff where email = $1")
        .bind(&e)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .is_some()
}

/// The app's `currentMember` with its own sign-in: the session's company (or the one asked for) and the person's role
/// on it. Owner and editor can do everything; a viewer can look at every agent. Anything missing is "Sign in first".
async fn own_member(
    db: &PgPool,
    cookie_header: &str,
    company_id: Option<&str>,
) -> Result<Member, AuthError> {
    use crate::own::{self, Role as R};
    let s = own::session_of(db, cookie_header, "")
        .await
        .ok()
        .flatten()
        .ok_or_else(AuthError::sign_in)?;
    let cid = company_id
        .map(str::to_owned)
        .or(s.company_id.clone())
        .ok_or_else(AuthError::sign_in)?;
    let role = own::role_on(db, &s.user.id, &cid)
        .await
        .ok()
        .flatten()
        .ok_or_else(AuthError::sign_in)?;
    let w: Option<(Option<String>, bool)> =
        sqlx::query_as("select name, paused from workspaces where id = $1::uuid")
            .bind(&cid)
            .fetch_optional(db)
            .await
            .ok()
            .flatten();
    let Some((name, false)) = w else {
        return Err(AuthError::sign_in());
    };
    let staff = is_staff(db, &s.user.email).await;
    Ok(Member {
        user: User {
            id: s.user.id,
            email: s.user.email,
            name: s.user.name,
        },
        company_id: cid,
        role: match role {
            R::Owner => Role::Owner,
            R::Editor => Role::Admin,
            R::Viewer => Role::Member,
        },
        card: None,
        access: if role == R::Viewer {
            [
                "search",
                "social",
                "newsletter",
                "outbound",
                "creatives",
                "pr",
                "abm",
                "ads",
            ]
            .iter()
            .map(|a| ((*a).to_owned(), Access::View))
            .collect()
        } else {
            HashMap::new()
        },
        company_name: name.unwrap_or_default(),
        // Your own install: no plans, so every agent is open.
        agents: None,
        staff,
    })
}

struct Row {
    workspace_id: String,
    role: String,
    card: Option<String>,
    access: serde_json::Value,
    company_name: Option<String>,
    agents: Option<Vec<String>>,
}

/// Memberships in approved, unpaused companies, most recently used first (`pipeline/access.ts` membershipsFor).
async fn memberships(db: &PgPool, email: &str) -> Result<Vec<Row>, sqlx::Error> {
    use sqlx::Row as _;
    let rows = sqlx::query(
        "select m.workspace_id::text as workspace_id, m.role, m.card, m.access, w.name as company_name, w.agents
           from members m join workspaces w on w.id = m.workspace_id
          where m.email = $1 and w.status = 'approved' and not w.paused
          order by m.last_active desc nulls last, m.joined_at desc nulls last",
    )
    .bind(email.trim().to_lowercase())
    .fetch_all(db)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Row {
            workspace_id: r.get("workspace_id"),
            role: r.get("role"),
            card: r.get("card"),
            access: r.get("access"),
            company_name: r.get("company_name"),
            agents: r.try_get("agents").ok().flatten(),
        })
        .collect())
}

/// Local mode's company: WORKSPACE_ID, or the first workspace, or a new one (`pipeline/server.ts` currentWorkspace).
async fn local_workspace(db: &PgPool, fixed: Option<&str>) -> Result<String, sqlx::Error> {
    if let Some(id) = fixed {
        return Ok(id.to_owned());
    }
    if let Some(id) = sqlx::query_scalar::<_, String>(
        "select id::text from workspaces order by created_at limit 1",
    )
    .fetch_optional(db)
    .await?
    {
        return Ok(id);
    }
    sqlx::query_scalar("insert into workspaces (name) values ('My company') returning id::text")
        .fetch_one(db)
        .await
}

/// Every approved, active company the person belongs to, most recently used first: (id, name, role).
pub async fn companies(
    db: &PgPool,
    email: &str,
) -> Result<Vec<(String, String, String)>, sqlx::Error> {
    Ok(memberships(db, email)
        .await?
        .into_iter()
        .map(|r| {
            (
                r.workspace_id,
                r.company_name.unwrap_or_else(|| "Company".into()),
                r.role,
            )
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(role: Role, access: &[(&str, Access)]) -> Member {
        Member {
            user: local_user(),
            company_id: "c".into(),
            role,
            card: None,
            access: access.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
            company_name: String::new(),
            agents: None,
            staff: false,
        }
    }

    #[test]
    fn levels_and_messages_match_node() {
        assert!(
            member(Role::Admin, &[])
                .require("ads", Access::Approve)
                .is_ok()
        );
        let m = member(
            Role::Member,
            &[("search", Access::View), ("abm", Access::Edit)],
        );
        assert!(m.require("search", Access::View).is_ok());
        assert_eq!(
            m.require("search", Access::Edit)
                .expect_err("denied")
                .message,
            "You need edit access for this"
        );
        assert_eq!(
            m.require("social", Access::View)
                .expect_err("denied")
                .message,
            "You don't have access to this agent"
        );
        assert!(
            m.require("outbound", Access::Edit).is_ok(),
            "abm grant counts for outbound"
        );
        assert_eq!(
            m.require("social", Access::View)
                .expect_err("denied")
                .body(),
            r#"{"error":"You don't have access to this agent"}"#
        );
        assert_eq!(default_need("GET"), Access::View);
        assert_eq!(default_need("POST"), Access::Edit);
    }

    #[test]
    fn company_cookie() {
        let id = "0b9c3f1e-2a4d-4c8e-9f00-1234567890ab";
        assert_eq!(
            chosen_company(&format!("x=1; gtm_company={id}")).as_deref(),
            Some(id)
        );
        assert_eq!(chosen_company("gtm_company=nope"), None);
    }
}
