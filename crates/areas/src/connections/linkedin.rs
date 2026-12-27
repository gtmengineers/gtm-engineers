//! Everyone's LinkedIn in a workspace (Node `pipeline/connections/linkedin.ts` + `linkedin-people.ts`).
//! The founder ('profile') is the company's own LinkedIn connection (the `connections` row, Composio user = the
//! company); each teammate connects their own LinkedIn through Composio under their own Composio user,
//! `<company>_li_<person>` (the live app's name, which LinkedIn posting already uses), one connected account per person
//! kept on `linkedin_people`. Connect links: a random 32-byte token in the URL; only its SHA-256 is stored; 7 days, can
//! be stopped; a new link for the same person stops the old one.
//! Who a connection is: GET /v2/userinfo, then up to 10 pages the person runs (organizationAcls + organizations), all
//! through Composio's proxy as that person's connected account. Never an account id or a token on screen.

use super::{Conns, Fail, text};
use crate::social::iso;
use crate::toolkit::js;
use gtm_connections::composio::enc;
use regex::Regex;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::sync::LazyLock;
use std::time::Duration;

pub const FOUNDER: &str = "profile";
pub const INVITE_DAYS: i64 = 7;
const API: &str = "https://api.linkedin.com";

static PERSON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{1,40}$").expect("re"));
static TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{30,60}$").expect("re"));
static ORG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^urn:li:organization:\d+$").expect("re"));
static ORG_IN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"urn:li:organization:\d+").expect("re"));
static PERSON_IN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"urn:li:person:[A-Za-z0-9_-]+").expect("re"));

/// A person id we let reach Composio and URLs (Node `okPerson`).
pub fn ok_person(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| PERSON.is_match(s))
}
/// A connect-link token's shape (anything else is "missing").
pub fn ok_token(t: &str) -> bool {
    TOKEN.is_match(t)
}
/// Composio user for one person: the company itself for the founder, else its own.
pub fn user_for(company: &str, person: &str) -> String {
    if person == FOUNDER {
        company.to_owned()
    } else {
        format!("{company}_li_{person}")
    }
}
fn hash_of(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

// ---- reading who it is --------------------------------------------------------------------------------------------
fn nn(v: Option<&Value>) -> Option<&Value> {
    v.filter(|x| !x.is_null())
}
fn unwrap(d: &Value) -> Value {
    ["response_data", "response_dict", "data"]
        .iter()
        .find_map(|k| nn(d.get(*k)))
        .unwrap_or(d)
        .clone()
}
fn https_only(v: Option<&Value>) -> Option<String> {
    text(v).filter(|s| s.starts_with("https://"))
}
fn first_localized(x: Option<&Value>) -> Option<&Value> {
    let l = x?.get("localized")?;
    if !js::truthy(l) {
        return None;
    }
    l.as_object()?.values().next()
}

/// The member from LinkedIn's userinfo, whatever shape it comes back in (Node `parseMe`).
pub fn parse_me(raw: &Value) -> Value {
    let d = match nn(Some(&unwrap(raw))) {
        Some(d) => d.clone(),
        None => json!({}),
    };
    let loc = |x: Option<&Value>| text(x).or_else(|| text(first_localized(x)));
    let either = |keys: &[&str]| keys.iter().find_map(|k| nn(d.get(*k)));
    let name = text(d.get("name")).unwrap_or_else(|| {
        let parts: Vec<String> = [
            loc(either(&["given_name", "localizedFirstName", "firstName"])),
            loc(either(&["family_name", "localizedLastName", "lastName"])),
        ]
        .into_iter()
        .flatten()
        .collect();
        if parts.is_empty() {
            "LinkedIn member".into()
        } else {
            parts.join(" ")
        }
    });
    let id_raw = ["author_id", "urn", "sub", "id", "person_id"]
        .iter()
        .find_map(|k| text(d.get(*k)));
    let urn = match id_raw {
        Some(i) if i.starts_with("urn:li:") => Value::String(i),
        Some(i) => Value::String(format!("urn:li:person:{i}")),
        None => PERSON_IN
            .find(&d.to_string())
            .map_or(Value::Null, |m| Value::String(m.as_str().to_owned())),
    };
    let pic = https_only(d.get("picture"))
        .or_else(|| https_only(d.get("profile_picture")))
        .or_else(|| https_only(d.pointer("/profilePicture/displayImage")))
        .or_else(|| {
            let els = d
                .pointer("/profilePicture/displayImage~/elements")?
                .as_array()?;
            https_only(els.last()?.pointer("/identifiers/0/identifier"))
        });
    let vanity = text(d.get("vanityName")).or_else(|| text(d.get("vanity_name")));
    let url = https_only(d.get("profile_url"))
        .or_else(|| https_only(d.get("public_profile_url")))
        .or_else(|| {
            vanity.map(|v| {
                format!(
                    "https://www.linkedin.com/in/{}",
                    crate::abm_linkedin::util::encode_uri_component(&v)
                )
            })
        });
    let mut o = Map::new();
    o.insert("urn".into(), urn);
    o.insert("name".into(), json!(name));
    if let Some(p) = pic {
        o.insert("photo".into(), json!(p));
    }
    if let Some(u) = url {
        o.insert("url".into(), json!(u));
    }
    if let Some(e) = text(d.get("email")) {
        o.insert("email".into(), json!(e));
    }
    Value::Object(o)
}

/// One page from the pages read (an ACL plus the organization's details), or None (Node `parseOrg`).
pub fn parse_org(raw: &Value) -> Option<Value> {
    let d = match nn(Some(&unwrap(raw))) {
        Some(d) => d.clone(),
        None => json!({}),
    };
    let urn = [
        "organization_urn",
        "organizationUrn",
        "organization",
        "organizationalTarget",
    ]
    .iter()
    .find_map(|k| text(d.get(*k)))
    .or_else(|| ORG_IN.find(&d.to_string()).map(|m| m.as_str().to_owned()))?;
    if !ORG.is_match(&urn) {
        return None;
    }
    let org = [
        "organization_details",
        "organization~",
        "organizationDetails",
        "details",
    ]
    .iter()
    .find_map(|k| nn(d.get(*k)))
    .unwrap_or(&d)
    .clone();
    let name = text(org.get("localizedName"))
        .or_else(|| text(first_localized(org.get("name"))))
        .or_else(|| text(org.get("name")))
        .or_else(|| text(d.get("localizedName")))
        .unwrap_or_else(|| "Company page".into());
    let vanity = text(org.get("vanityName")).or_else(|| text(d.get("vanityName")));
    let logo = https_only(org.get("logo_url")).or_else(|| https_only(org.get("logoUrl")));
    let mut o = Map::new();
    o.insert("urn".into(), json!(urn));
    o.insert("name".into(), json!(name));
    if let Some(v) = vanity {
        o.insert(
            "url".into(),
            json!(format!(
                "https://www.linkedin.com/company/{}",
                crate::abm_linkedin::util::encode_uri_component(&v)
            )),
        );
    }
    if let Some(l) = logo {
        o.insert("logo".into(), json!(l));
    }
    Some(Value::Object(o))
}

/// LinkedIn through Composio's proxy, as one person's connected account.
pub struct LiProxy<'a> {
    pub conns: &'a Conns,
    pub company: &'a str,
    pub user: String,
    pub account: Option<String>,
}
impl LiProxy<'_> {
    async fn call(&self, path: &str, rest: bool) -> Result<Value, String> {
        let c = self
            .conns
            .client(self.company)
            .await
            .map_err(|e| e.message)?;
        let account = self.account.as_deref().ok_or("401 not connected")?;
        let mut req = json!({ "endpoint": format!("{API}{path}"), "method": "GET", "connected_account_id": account, "user_id": self.user });
        if rest {
            let version = std::env::var("LINKEDIN_API_VERSION")
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "202610".into());
            req["parameters"] = json!([
                { "type": "header", "name": "LinkedIn-Version", "value": version },
                { "type": "header", "name": "X-Restli-Protocol-Version", "value": "2.0.0" },
            ]);
        }
        let (ok, http, j) = c
            .request(
                "POST",
                "v3",
                "/tools/execute/proxy",
                Some(&req),
                Duration::from_secs(60),
            )
            .await
            .map_err(|e| format!("502 {e}"))?;
        let status = j["status"]
            .as_u64()
            .and_then(|s| u16::try_from(s).ok())
            .unwrap_or(http);
        if !ok || status >= 400 {
            return Err(format!(
                "{status} {}",
                js::slice(&j["data"].to_string(), 300)
            ));
        }
        Ok(j["data"].clone())
    }
    /// Who the member is.
    pub async fn me(&self) -> Result<Value, String> {
        self.call("/v2/userinfo", false).await
    }
    /// The page the member administers at `start` (one per call), with its details.
    pub async fn org(&self, start: u32) -> Result<Value, String> {
        let acl = self
            .call(
                &format!("/rest/organizationAcls?q=roleAssignee&role=ADMINISTRATOR&state=APPROVED&start={start}&count=1"),
                true,
            )
            .await?;
        let first = &acl["elements"][0];
        let urn = text(nn(first.get("organization")).or_else(|| first.get("organizationTarget")))
            .unwrap_or_default();
        if !ORG.is_match(&urn) {
            return Err("No organizations found".into());
        }
        let id = urn.rsplit(':').next().unwrap_or("");
        let details = self
            .call(&format!("/rest/organizations/{}", enc(id)), true)
            .await
            .ok()
            .filter(|d| !d.is_null())
            .unwrap_or_else(|| json!({}));
        Ok(json!({ "organization": urn, "organization_details": details }))
    }
    /// Who the connection is: the member, plus every page they run (up to 10). Pages fail quietly.
    pub async fn read_account(&self) -> Result<Value, String> {
        let mut me = parse_me(&self.me().await?);
        me["pages"] = Value::Array(self.pages().await);
        Ok(me)
    }
    /// Every page the member runs (up to 10). Fails quietly.
    pub async fn pages(&self) -> Vec<Value> {
        let mut pages: Vec<Value> = vec![];
        for start in 0..10 {
            let Ok(raw) = self.org(start).await else {
                break;
            };
            let Some(org) = parse_org(&raw) else { break };
            if pages.iter().any(|p| p["urn"] == org["urn"]) {
                break;
            }
            pages.push(org);
        }
        pages
    }
}

// ---- everyone's connections ---------------------------------------------------------------------------------------
/// One LinkedIn connection: the founder's row or a teammate's.
#[derive(Debug, Clone, Default)]
pub struct LiConn {
    pub person: String,
    pub name: String,
    pub status: String,
    pub account_id: Option<String>,
    pub info: Value,
    pub info_at: Option<String>,
    pub prefs: Value,
}

type FounderRow = (Option<String>, String, Option<Value>, Option<String>, Value);
type MateRow = (
    String,
    String,
    Option<String>,
    String,
    Option<Value>,
    Option<String>,
);

/// The founder's row (`connections`, tool linkedin), if any.
pub async fn founder_row(c: &Conns, company: &str) -> Result<Option<LiConn>, sqlx::Error> {
    let f: Option<FounderRow> = sqlx::query_as(&format!(
        "select account_id, status, account_info, {}, prefs from connections where company_id::text = $1 and tool_key = 'linkedin'",
        iso("account_info_at")
    ))
    .bind(company)
    .fetch_optional(&c.db)
    .await?;
    Ok(f.map(|(account_id, status, info, info_at, prefs)| {
        let info = info.unwrap_or(Value::Null);
        LiConn {
            person: FOUNDER.into(),
            name: info["name"].as_str().unwrap_or("").into(),
            status,
            account_id,
            info,
            info_at,
            prefs,
        }
    }))
}

/// Everyone's LinkedIn: the founder first, then teammates in the order they joined.
pub async fn li_connections(c: &Conns, company: &str) -> Result<Vec<LiConn>, sqlx::Error> {
    let mut out: Vec<LiConn> = founder_row(c, company).await?.into_iter().collect();
    let mates: Vec<MateRow> = sqlx::query_as(&format!(
        "select person_id, name, account_id, status, account_info, {} from linkedin_people
          where company_id::text = $1 and person_id <> $2 order by connected_at nulls last, person_id",
        iso("account_info_at")
    ))
    .bind(company)
    .bind(FOUNDER)
    .fetch_all(&c.db)
    .await?;
    for (person, name, account_id, status, info, info_at) in mates {
        let info = info.unwrap_or(Value::Null);
        out.push(LiConn {
            name: info["name"].as_str().map_or(name, str::to_owned),
            person,
            status,
            account_id,
            info,
            info_at,
            prefs: Value::Null,
        });
    }
    Ok(out)
}

/// What the screens get for the founder: who, their pages, who posts (defaults to the member). Node `publicInfo`.
pub fn public_info(row: Option<&LiConn>) -> Value {
    let Some(row) = row else { return Value::Null };
    let a = &row.info;
    if a.is_null() {
        return Value::Null;
    }
    let pages = a["pages"].clone();
    let pref = row.prefs["post_as"].as_str().filter(|p| {
        !p.is_empty()
            && (a["urn"] == *p
                || pages
                    .as_array()
                    .is_some_and(|ps| ps.iter().any(|x| x["urn"] == *p)))
    });
    let post_as = pref.map_or_else(|| a["urn"].clone(), |p| json!(p));
    let mut out = json!({ "name": a["name"], "photo": nn(a.get("photo")).cloned().unwrap_or(Value::Null),
            "url": nn(a.get("url")).cloned().unwrap_or(Value::Null), "urn": a["urn"], "pages": pages,
            "postAs": post_as, "checked": row.info_at });
    let h = &a["health"];
    if h.is_object() && h["ok"] != true {
        out["refusedSince"] = nn(h.get("since"))
            .cloned()
            .unwrap_or_else(|| h["at"].clone());
    }
    out
}

/// One author anyone connected can post as.
pub struct Author {
    pub urn: String,
    pub name: Value,
    pub page: bool,
    pub person: String,
}
/// Each connected person, then every page any of them runs (once each).
pub fn authors(conns: &[LiConn]) -> Vec<Author> {
    let live: Vec<&LiConn> = conns
        .iter()
        .filter(|c| c.status == "active" && js::truthy(&c.info["urn"]))
        .collect();
    let mut out: Vec<Author> = live
        .iter()
        .map(|c| Author {
            urn: js::string(&c.info["urn"]),
            name: c.info["name"].clone(),
            page: false,
            person: c.person.clone(),
        })
        .collect();
    for c in &live {
        for p in c.info["pages"].as_array().into_iter().flatten() {
            let urn = js::string(&p["urn"]);
            if !out.iter().any(|x| x.urn == urn) {
                out.push(Author {
                    urn,
                    name: p["name"].clone(),
                    page: true,
                    person: c.person.clone(),
                });
            }
        }
    }
    out
}

/// Who posts, kept in company_state 'linkedin' (the founder's older prefs still count).
pub async fn post_as_pref(c: &Conns, company: &str, conns: &[LiConn]) -> Option<String> {
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'linkedin'",
    )
    .bind(company)
    .fetch_optional(&c.db)
    .await
    .ok()
    .flatten();
    let v = doc
        .as_ref()
        .and_then(|d| nn(d.get("post_as")).cloned())
        .or_else(|| {
            conns
                .iter()
                .find(|c| c.person == FOUNDER)
                .and_then(|c| nn(c.prefs.get("post_as")).cloned())
        });
    v.and_then(|v| v.as_str().map(str::to_owned))
}

/// Save Post as: a connected person or a page one of them runs. False when it isn't.
pub async fn set_post_as(c: &Conns, company: &str, urn: &str) -> Result<bool, sqlx::Error> {
    if !authors(&li_connections(c, company).await?)
        .iter()
        .any(|a| a.urn == urn)
    {
        return Ok(false);
    }
    // Only new posts follow the change: the ones already scheduled keep who they were approved for.
    crate::social::publish::keep_authors(&c.db, company).await?;
    sqlx::query(
        "insert into company_state (company_id, key, doc, updated_by) values ($1, 'linkedin', jsonb_build_object('post_as', $2::text), 'linkedin')
         on conflict (company_id, key) do update set doc = company_state.doc || jsonb_build_object('post_as', $2::text),
           version = company_state.version + 1, updated_at = now()",
    )
    .bind(company)
    .bind(urn)
    .execute(&c.db)
    .await?;
    Ok(true)
}

/// Does LinkedIn still accept the founder's connection (asked hourly), who it is and their pages (a day; again on a
/// new account or when `force`).
pub async fn refresh_account(c: &Conns, company: &str, force: bool) {
    use super::linkedin_health as H;
    let row: Option<(Option<String>, String, Option<Value>, bool)> = sqlx::query_as(
        "select account_id, status, account_info, coalesce(account_info_at > now() - interval '1 day', false)
           from connections where company_id::text = $1 and tool_key = 'linkedin'",
    )
    .bind(company)
    .fetch_optional(&c.db)
    .await
    .ok()
    .flatten();
    let Some((account, status, info, recent)) = row else {
        return;
    };
    let info = info.unwrap_or(Value::Null);
    let acct = account.as_deref();
    if status != "active" && !H::held_by_us(&info, acct) {
        return;
    }
    let info_fresh = recent && info["for"] == json!(acct);
    if !force && info_fresh && H::health_fresh(&info, acct) {
        return;
    }
    let li = LiProxy {
        conns: c,
        company,
        user: company.to_owned(),
        account: account.clone(),
    };
    let who = H::Who {
        company,
        person: FOUNDER,
        account: acct,
    };
    H::check_connection(c, &who, &info, force || !info_fresh, &li).await;
}

// ---- connect links ------------------------------------------------------------------------------------------------
pub fn link_for(c: &Conns, token: &str) -> String {
    format!("{}/connect/linkedin/{token}", c.app_url)
}

/// A new connect link for one person (stops any earlier one). The token is returned once and never stored.
pub async fn create_invite(
    c: &Conns,
    company: &str,
    person: &str,
    name: &str,
    by: &str,
) -> Result<Value, Fail> {
    if !PERSON.is_match(person) {
        return Err(Fail::new("refused", "Unknown person"));
    }
    let mut raw = [0u8; 32];
    let mut idb = [0u8; 8];
    getrandom::fill(&mut raw).map_err(|e| Fail::new("refused", e.to_string()))?;
    getrandom::fill(&mut idb).map_err(|e| Fail::new("refused", e.to_string()))?;
    use base64::Engine;
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw);
    let id = hex::encode(idb);
    let nm = js::slice(js::trim(name), 80);
    let by = js::slice(by, 80);
    let mut tx = c.db.begin().await?;
    sqlx::query("update linkedin_invites set revoked_at = now() where company_id::text = $1 and person_id = $2 and revoked_at is null")
        .bind(company)
        .bind(person)
        .execute(&mut *tx)
        .await?;
    let expires: String = sqlx::query_scalar(&format!(
        "insert into linkedin_invites (id, token_hash, company_id, person_id, person_name, invited_by, created_at, expires_at)
         values ($1, $2, $3::uuid, $4, $5, $6, now(), now() + interval '{INVITE_DAYS} days') returning {}",
        iso("expires_at")
    ))
    .bind(&id)
    .bind(hash_of(&token))
    .bind(company)
    .bind(person)
    .bind(&nm)
    .bind(&by)
    .fetch_one(&mut *tx)
    .await?;
    if person != FOUNDER {
        sqlx::query(
            "insert into linkedin_people (company_id, person_id, name, invited_by) values ($1::uuid, $2, $3, $4)
             on conflict (company_id, person_id) do update set name = case when excluded.name <> '' then excluded.name else linkedin_people.name end,
               invited_by = excluded.invited_by",
        )
        .bind(company)
        .bind(person)
        .bind(&nm)
        .bind(&by)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(json!({ "id": id, "url": link_for(c, &token), "expires": expires }))
}

pub async fn revoke_invite(c: &Conns, company: &str, id: &str) -> Result<bool, sqlx::Error> {
    let n = sqlx::query("update linkedin_invites set revoked_at = now() where company_id::text = $1 and id = $2 and revoked_at is null")
        .bind(company)
        .bind(id)
        .execute(&c.db)
        .await?
        .rows_affected();
    Ok(n > 0)
}

/// Links still open, newest per person. Never the token.
pub async fn open_invites(c: &Conns, company: &str) -> Result<Vec<Value>, sqlx::Error> {
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "select json_build_object('id', id, 'person', person_id, 'name', person_name, 'by', invited_by, 'expires', {}, 'opened', used_at is not null)
           from linkedin_invites where company_id::text = $1 and revoked_at is null and expires_at > now() order by created_at desc",
        iso("expires_at")
    ))
    .bind(company)
    .fetch_all(&c.db)
    .await?;
    let mut seen = std::collections::HashSet::new();
    Ok(rows
        .into_iter()
        .filter(|r| seen.insert(js::string(&r["person"])))
        .collect())
}

/// One connect link as the public page sees it.
#[derive(Debug, Clone)]
pub struct Invite {
    pub id: String,
    pub company: String,
    pub person: String,
    pub person_name: String,
    pub invited_by: String,
}
#[derive(Debug, Clone)]
pub enum InviteView {
    Missing,
    Expired,
    Revoked,
    Open(Invite),
    Done(Invite),
}

/// What a token stands for. Unknown tokens look the same whatever the reason.
pub async fn invite_by_token(c: &Conns, token: &str) -> Result<InviteView, sqlx::Error> {
    if !ok_token(token) {
        return Ok(InviteView::Missing);
    }
    type Row = (String, String, String, String, String, bool, bool, bool);
    let r: Option<Row> = sqlx::query_as(
        "select i.id, i.company_id::text, i.person_id, i.person_name, i.invited_by, i.revoked_at is not null,
                i.used_at is not null, i.expires_at <= now()
           from linkedin_invites i join workspaces w on w.id = i.company_id where i.token_hash = $1",
    )
    .bind(hash_of(token))
    .fetch_optional(&c.db)
    .await?;
    let Some((id, company, person, person_name, invited_by, revoked, used, expired)) = r else {
        return Ok(InviteView::Missing);
    };
    if revoked {
        return Ok(InviteView::Revoked);
    }
    let inv = Invite {
        id,
        company,
        person,
        person_name,
        invited_by,
    };
    let on = li_connections(c, &inv.company)
        .await?
        .iter()
        .any(|x| x.person == inv.person && x.status == "active");
    if on && used {
        return Ok(InviteView::Done(inv));
    }
    if expired {
        return Ok(InviteView::Expired);
    }
    Ok(InviteView::Open(inv))
}

/// What the public connect page shows for a token (Node `inviteByToken` without the invite itself; the page read it on
/// the server before the screens move): `{ state: missing }`, or revoked / expired / open / done with who invited, the
/// company, the person and, once connected, who LinkedIn says they are.
pub async fn invite_page_view(c: &Conns, token: &str) -> Result<Value, sqlx::Error> {
    if !ok_token(token) {
        return Ok(json!({ "state": "missing" }));
    }
    type Row = (String, String, String, String, bool, bool, bool);
    let r: Option<Row> = sqlx::query_as(
        "select i.company_id::text, w.name, i.person_id, i.person_name, i.revoked_at is not null, i.used_at is not null,
                i.expires_at <= now()
           from linkedin_invites i join workspaces w on w.id = i.company_id where i.token_hash = $1",
    )
    .bind(hash_of(token))
    .fetch_optional(&c.db)
    .await?;
    let by_row: Option<String> =
        sqlx::query_scalar("select invited_by from linkedin_invites where token_hash = $1")
            .bind(hash_of(token))
            .fetch_optional(&c.db)
            .await?;
    let Some((company, company_name, person, person_name, revoked, used, expired)) = r else {
        return Ok(json!({ "state": "missing" }));
    };
    let by = by_row
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| "Your team".into());
    if revoked {
        return Ok(json!({ "state": "revoked", "by": by, "company": company_name }));
    }
    let conn = li_connections(c, &company)
        .await?
        .into_iter()
        .find(|x| x.person == person);
    if let Some(cn) = conn.filter(|x| x.status == "active" && used) {
        let mut v = json!({ "state": "done", "by": by, "company": company_name, "name": person_name, "photo": cn.info["photo"].clone() });
        if let Some(n) = cn.info["name"].as_str() {
            v["connectedAs"] = json!(n);
        }
        return Ok(v);
    }
    if expired {
        return Ok(json!({ "state": "expired", "by": by, "company": company_name }));
    }
    Ok(json!({ "state": "open", "by": by, "company": company_name, "name": person_name }))
}

/// Start one person's LinkedIn sign-in (from a link, or Reconnect for the founder): the sign-in link.
pub async fn start_person(
    c: &Conns,
    company: &str,
    person: &str,
    name: &str,
    by: &str,
    callback: &str,
) -> Result<String, Fail> {
    let client = c.client(company).await?;
    if !PERSON.is_match(person) {
        return Err(Fail::new("refused", "Unknown person"));
    }
    let auth = c
        .service()
        .auth_config(&client, "linkedin")
        .await
        .map_err(|e| {
            eprintln!("linkedin auth config: {e:?}");
            Fail::new("refused", "No sign-in link came back")
        })?
        .ok_or_else(|| Fail::new("no_auth_config", "LinkedIn isn't ready to connect yet"))?;
    let j = client
        .api("POST", "v3", "/connected_accounts/link", Some(&json!({ "auth_config_id": auth, "user_id": user_for(company, person), "callback_url": callback })))
        .await
        .map_err(|e| {
            eprintln!("linkedin link: {e:?}");
            Fail::new("refused", "No sign-in link came back")
        })?;
    let url = text(nn(j.get("redirect_url")).or_else(|| j.get("redirectUrl"))).unwrap_or_default();
    if !url.starts_with("https://") {
        return Err(Fail::new("refused", "No sign-in link came back"));
    }
    let acct = j
        .get("connected_account_id")
        .and_then(Value::as_str)
        .map(str::to_owned);
    if person == FOUNDER {
        sqlx::query(
            "insert into connections (company_id, tool_key, provider, account_id, status, connected_by, last_checked_at, last_error)
             values ($1::uuid, 'linkedin', 'composio', $2, 'initiated', $3, now(), null)
             on conflict (company_id, tool_key) do update set provider = 'composio', account_id = excluded.account_id, status = 'initiated',
               connected_by = excluded.connected_by, last_checked_at = now(), last_error = null",
        )
        .bind(company)
        .bind(&acct)
        .bind(by)
        .execute(&c.db)
        .await?;
    } else {
        sqlx::query(
            "insert into linkedin_people (company_id, person_id, name, account_id, status, invited_by, last_checked_at)
             values ($1::uuid, $2, $3, $4, 'initiated', $5, now())
             on conflict (company_id, person_id) do update set account_id = excluded.account_id, status = 'initiated',
               last_checked_at = now(), last_error = null",
        )
        .bind(company)
        .bind(person)
        .bind(name)
        .bind(&acct)
        .bind(by)
        .execute(&c.db)
        .await?;
    }
    Ok(url)
}

/// "Connect LinkedIn" on the public page: that person's sign-in; back to /api/connect/linkedin/<token>/done.
pub async fn start_from_invite(c: &Conns, token: &str) -> Result<String, Fail> {
    let inv = match invite_by_token(c, token).await? {
        InviteView::Open(i) | InviteView::Done(i) => i,
        _ => return Err(Fail::new("refused", "This link no longer works")),
    };
    let back = format!("{}/api/connect/linkedin/{token}/done", c.app_url);
    start_person(
        c,
        &inv.company,
        &inv.person,
        &inv.person_name,
        &inv.invited_by,
        &back,
    )
    .await
}

/// Back from LinkedIn's sign-in through a link: read that person's state from Composio, mark the link used.
pub async fn finish_from_invite(c: &Conns, token: &str) -> Result<(), sqlx::Error> {
    let inv = match invite_by_token(c, token).await? {
        InviteView::Open(i) | InviteView::Done(i) => i,
        _ => return Ok(()),
    };
    if inv.person == FOUNDER {
        let _ = c.service().refresh(&inv.company).await;
        refresh_account(c, &inv.company, false).await;
    } else {
        refresh_people(c, &inv.company, Some(&inv.person), true).await;
    }
    let on = li_connections(c, &inv.company)
        .await?
        .iter()
        .any(|x| x.person == inv.person && x.status == "active");
    if on {
        sqlx::query("update linkedin_invites set used_at = coalesce(used_at, now()) where id = $1")
            .bind(&inv.id)
            .execute(&c.db)
            .await?;
    }
    Ok(())
}

// ---- keeping teammates' states fresh ------------------------------------------------------------------------------
/// Pull teammates' statuses from Composio (each under their own user) and read who they are once active.
pub async fn refresh_people(c: &Conns, company: &str, only: Option<&str>, force: bool) -> usize {
    let Ok(client) = c.client(company).await else {
        return 0;
    };
    type Row = (String, Option<String>, String, Option<Value>, bool);
    let rows: Vec<Row> = match sqlx::query_as(
        "select person_id, account_id, status, account_info, coalesce(account_info_at > now() - interval '1 day', false)
           from linkedin_people
          where company_id::text = $1 and person_id <> $2 and status <> 'invited' and ($3::text is null or person_id = $3)
            and ($4 or last_checked_at is null or last_checked_at < now() - interval '1 minute')",
    )
    .bind(company)
    .bind(FOUNDER)
    .bind(only)
    .bind(force)
    .fetch_all(&c.db)
    .await
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("linkedin people: {e}");
            return 0;
        }
    };
    let mut n = 0;
    for (person, account, status, info, recent) in rows {
        let user = user_for(company, &person);
        let Ok(j) = client
            .api(
                "GET",
                "v3",
                &format!(
                    "/connected_accounts?user_ids={}&toolkit_slugs=linkedin&limit=20",
                    enc(&user)
                ),
                None,
            )
            .await
        else {
            continue;
        };
        let slug = |x: &Value| {
            text(nn(x.pointer("/toolkit/slug")).or_else(|| x.get("toolkit_slug")))
                .unwrap_or_else(|| "linkedin".into())
                .to_lowercase()
        };
        let when = |x: &Value| {
            js::string(
                nn(x.get("updated_at"))
                    .or_else(|| nn(x.get("created_at")))
                    .unwrap_or(&json!("")),
            )
        };
        let mut items: Vec<Value> = j["items"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|x| slug(x) == "linkedin")
            .collect();
        items.sort_by_key(|x| std::cmp::Reverse(when(x)));
        let st_of = |x: &Value| {
            gtm_connections::Status::from_composio(x["status"].as_str().unwrap_or("")).as_str()
        };
        let it = items
            .iter()
            .find(|x| st_of(x) == "active")
            .or(items.first());
        let st: String = match it {
            Some(x) => st_of(x).to_owned(),
            None if status == "active" || status == "initiated" => "revoked".into(),
            None => status.clone(),
        };
        let acct = it.map_or(account.clone(), |x| Some(js::string(&x["id"])));
        let why = if st == "active" {
            None
        } else {
            it.and_then(|x| text(x.get("status_reason")))
                .map(|r| js::slice(&r, 200))
        };
        let _ = sqlx::query(
            "update linkedin_people set status = $3, account_id = $4, last_checked_at = now(), last_error = $5,
               connected_at = case when $3 = 'active' then coalesce(connected_at, now()) else connected_at end
             where company_id::text = $1 and person_id = $2",
        )
        .bind(company)
        .bind(&person)
        .bind(&st)
        .bind(&acct)
        .bind(why)
        .execute(&c.db)
        .await;
        n += 1;
        use super::linkedin_health as H;
        let info = info.unwrap_or(Value::Null);
        // LinkedIn refused this account at the last hourly ask: it stays expired until LinkedIn accepts it again.
        if st == "active" && info["health"].is_object() && H::held_by_us(&info, acct.as_deref()) {
            let h = &info["health"];
            let since = h["since"]
                .as_str()
                .or_else(|| h["at"].as_str())
                .unwrap_or("");
            let _ = sqlx::query("update linkedin_people set status = 'expired', last_error = $3 where company_id::text = $1 and person_id = $2")
                .bind(company)
                .bind(&person)
                .bind(H::refusal_line(since))
                .execute(&c.db)
                .await;
        }
        if st != "active" {
            continue;
        }
        let fresh = recent && info["for"] == json!(acct.clone());
        if fresh && H::health_fresh(&info, acct.as_deref()) && !force {
            continue;
        }
        let li = LiProxy {
            conns: c,
            company,
            user: user.clone(),
            account: acct.clone(),
        };
        let who = H::Who {
            company,
            person: &person,
            account: acct.as_deref(),
        };
        H::check_connection(c, &who, &info, !fresh || force, &li).await;
    }
    n
}

/// Take a teammate off LinkedIn: remove their account at Composio, stop their links, forget the row.
pub async fn remove_person(c: &Conns, company: &str, person: &str) -> Result<(), Fail> {
    if !PERSON.is_match(person) || person == FOUNDER {
        return Ok(());
    }
    let account: Option<Option<String>> = sqlx::query_scalar(
        "select account_id from linkedin_people where company_id::text = $1 and person_id = $2",
    )
    .bind(company)
    .bind(person)
    .fetch_optional(&c.db)
    .await?;
    if let (Some(Some(id)), Ok(client)) = (account, c.client(company).await) {
        match client
            .api(
                "DELETE",
                "v3",
                &format!("/connected_accounts/{}", enc(&id)),
                None,
            )
            .await
        {
            Ok(_) => {}
            Err(gtm_connections::ConnectError::Refused(m)) if m.contains(" 404:") => {}
            Err(e) => return Err(e.into()),
        }
    }
    sqlx::query("update linkedin_invites set revoked_at = now() where company_id::text = $1 and person_id = $2 and revoked_at is null")
        .bind(company)
        .bind(person)
        .execute(&c.db)
        .await?;
    sqlx::query("delete from linkedin_people where company_id::text = $1 and person_id = $2")
        .bind(company)
        .bind(person)
        .execute(&c.db)
        .await?;
    Ok(())
}

// ---- what the screens get -----------------------------------------------------------------------------------------
/// Everyone's LinkedIn for the screens: people, authors, who posts, open links. Never an account id or a token.
pub async fn public_linkedin(c: &Conns, company: &str) -> Result<Value, sqlx::Error> {
    let conns = li_connections(c, company).await?;
    let people: Vec<Value> = conns
        .iter()
        .map(|x| {
            let i = &x.info;
            json!({ "person": x.person,
                    "name": nn(i.get("name")).cloned().unwrap_or_else(|| json!(x.name)),
                    "photo": nn(i.get("photo")).cloned().unwrap_or(Value::Null),
                    "url": nn(i.get("url")).cloned().unwrap_or(Value::Null),
                    "urn": nn(i.get("urn")).cloned().unwrap_or(Value::Null),
                    "pages": nn(i.get("pages")).cloned().unwrap_or_else(|| json!([])),
                    "status": x.status, "checked": x.info_at,
                    // why it isn't working, in plain words.
                    "error": super::linkedin_health::refusal_of(&x.status, i, x.account_id.as_deref()) })
        })
        .collect();
    let all = authors(&conns);
    let pref = post_as_pref(c, company, &conns).await;
    // A choice that isn't there any more shows as not chosen (posts wait for a new one); no choice yet is the founder.
    let post_as = match pref.filter(|p| !p.is_empty()) {
        Some(p) => Some(p).filter(|p| all.iter().any(|a| &a.urn == p)),
        None => all
            .iter()
            .find(|a| a.person == FOUNDER && !a.page)
            .or(all.first())
            .map(|a| a.urn.clone()),
    };
    Ok(json!({
        "people": people,
        "authors": all.iter().map(|a| json!({ "urn": a.urn, "name": a.name, "page": a.page })).collect::<Vec<_>>(),
        "postAs": post_as,
        "invites": open_invites(c, company).await?,
    }))
}
