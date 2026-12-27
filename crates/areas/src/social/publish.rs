//! LinkedIn posting (Node `pipeline/social/publish.ts`). Approved posts sit in the workspace's 'gtm' document
//! (`social.posts`) with state "scheduled" and an ISO slot. Every minute the worker publishes the due ones through the
//! connection of whoever the post goes out as.
//!   success → state "posted", postedAt, postUrl; failure → state "review" with failed: { reason }.
//! `social_publishes` keeps one row per post so nothing goes out twice; the doc is written with its version, and a
//! lost race re-applies the result to the newer copy.
//!
//! LinkedIn calls go through the company's connections (Composio's proxy, as the person's connected account).
//! Difference from Node: Node uploads a post's pictures with the connection's own token; Composio never hands the
//! token out, so pictures go through Composio's own LinkedIn upload-image action instead. If that
//! fails nothing is posted: the post goes back to the customer with the reason (a text-only post is not what they
//! approved).

use super::Social;
use crate::toolkit::js;
use crate::write::{BoxFut, t};
use gtm_db::effects;
use regex::Regex;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, LazyLock};

pub const FOUNDER: &str = "profile";
/// Posts that missed their time by more than this go back to the customer instead of posting late.
pub const LATE_MS: i64 = 3 * 3_600_000;
const MAX: usize = 3000;

pub mod slug {
    pub const ME: &str = "LINKEDIN_GET_MY_INFO";
    pub const POST: &str = "LINKEDIN_CREATE_LINKED_IN_POST";
    pub const COMMENT: &str = "LINKEDIN_CREATE_COMMENT_ON_POST";
    pub const UPLOAD_IMAGE: &str = "LINKEDIN_UPLOAD_IMAGE";
}

/// The one door to LinkedIn: `execute` returns LinkedIn's answer, or an error with a short reason (status first).
pub trait LinkedIn: Send + Sync {
    fn execute<'a>(&'a self, slug: &'a str, args: Value) -> BoxFut<'a, Result<Value, String>>;
    /// Upload one picture; LinkedIn's image `{name, mimetype, id}`.
    fn upload_image<'a>(
        &'a self,
        bytes: Vec<u8>,
        name: String,
        mimetype: String,
        owner: String,
    ) -> BoxFut<'a, Result<Value, String>>;
}
/// The client for one person's LinkedIn connection.
pub trait LinkedInFor: Send + Sync {
    fn client(&self, company: &str, conn: &LiConn) -> Arc<dyn LinkedIn>;
}

/// One LinkedIn connection that can post: the founder's row or a teammate's.
#[derive(Debug, Clone, Default)]
pub struct LiConn {
    pub person: String,
    /// Who the connection belongs to: the company for the founder, `<company>_li_<person>` for a teammate.
    pub user: String,
    pub name: String,
    pub status: String,
    pub account_id: Option<String>,
    /// `{urn, name, pages: [{urn, name}]}`
    pub account_info: Value,
    pub prefs: Value,
}

type MateRow = (String, String, Option<String>, String, Option<Value>);
type PrevRow = (
    String,
    Option<String>,
    Option<String>,
    chrono::DateTime<chrono::Utc>,
);

/// Everyone's LinkedIn: the founder's connection first, then each teammate's.
pub async fn li_connections(db: &PgPool, company: &str) -> Result<Vec<LiConn>, sqlx::Error> {
    let f: Option<(Option<String>, String, Option<Value>, Value)> = sqlx::query_as(
        "select account_id, status, account_info, prefs from connections where company_id::text = $1 and tool_key = 'linkedin'",
    )
    .bind(company)
    .fetch_optional(db)
    .await?;
    let mates: Vec<MateRow> = sqlx::query_as(
        "select person_id, name, account_id, status, account_info from linkedin_people where company_id::text = $1 and person_id <> $2
         order by connected_at nulls last, person_id",
    )
    .bind(company)
    .bind(FOUNDER)
    .fetch_all(db)
    .await?;
    let mut out = vec![];
    if let Some((account_id, status, info, prefs)) = f {
        let info = info.unwrap_or(Value::Null);
        out.push(LiConn {
            person: FOUNDER.into(),
            user: company.into(),
            name: info["name"].as_str().unwrap_or("").into(),
            status,
            account_id,
            account_info: info,
            prefs,
        });
    }
    for (person, name, account_id, status, info) in mates {
        let info = info.unwrap_or(Value::Null);
        out.push(LiConn {
            user: format!("{company}_li_{person}"),
            name: info["name"].as_str().map_or(name, str::to_owned),
            person,
            status,
            account_id,
            account_info: info,
            prefs: Value::Null,
        });
    }
    Ok(out)
}

/// Who the founder's posts (and page posts) go out as: company_state 'linkedin', else the older connection prefs.
pub async fn post_as_pref(db: &PgPool, company: &str, conns: &[LiConn]) -> Option<String> {
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'linkedin'",
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let v = doc
        .as_ref()
        .map(|d| d["post_as"].clone())
        .filter(|v| !v.is_null())
        .or_else(|| {
            conns
                .iter()
                .find(|c| c.person == FOUNDER)
                .map(|c| c.prefs["post_as"].clone())
        });
    v.and_then(|v| v.as_str().map(str::to_owned))
}

/// The saved "Post as" isn't on any connected LinkedIn.
pub const PAGE_GONE: &str = "The page or person you post as isn't on your connected LinkedIn any more · choose Post as in Connections";

/// Who an approved post goes out as, saved on it with the approval (`postAs: {urn, name}`).
pub fn saved_author(p: &Value) -> Option<(&str, &str)> {
    p["postAs"]["urn"]
        .as_str()
        .filter(|u| !u.is_empty())
        .map(|u| (u, p["postAs"]["name"].as_str().unwrap_or("")))
}

/// Who holds this person or page: its name and whose connection (index into `conns`).
fn holder(
    urn: &str,
    conns: &[LiConn],
    on: impl Fn(&LiConn) -> bool,
) -> Option<(String, String, usize)> {
    conns
        .iter()
        .enumerate()
        .filter(|(_, c)| on(c))
        .find_map(|(i, c)| {
            let info = &c.account_info;
            if info["urn"] == urn {
                return Some((urn.into(), t(&info["name"]), i));
            }
            let pg = info["pages"].as_array()?.iter().find(|x| x["urn"] == urn)?;
            Some((urn.into(), t(&pg["name"]), i))
        })
}

/// Who this post goes out as: the person or page saved when it was approved, never whoever Post as says today. One
/// without a saved author (nobody was connected yet) follows `author_for`.
pub fn author_of_post(
    p: &Value,
    conns: &[LiConn],
    post_as: Option<&str>,
    name_of: &dyn Fn(&str) -> Option<String>,
) -> Result<(String, String, usize), String> {
    let Some((urn, name)) = saved_author(p) else {
        return author_for(p["account"].as_str().unwrap_or(""), conns, post_as, name_of);
    };
    if let Some(found) = holder(urn, conns, |c| c.status == "active") {
        return Ok(found);
    }
    let name = holder(urn, conns, |_| true)
        .map(|x| x.1)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| name.to_owned());
    Err(if name.is_empty() {
        "The page or person this post was approved for isn't connected any more · reconnect it, or choose who this post goes out as".into()
    } else {
        format!(
            "This post was approved to go out as {name}, who isn't connected any more · reconnect it, or choose who this post goes out as"
        )
    })
}

/// The author to save with an approval: who Post as (or the teammate) means now, also while their sign-in is out.
/// None when nobody can be named yet.
pub fn author_to_save(account: &str, conns: &[LiConn], post_as: Option<&str>) -> Option<Value> {
    let chosen = post_as.filter(|u| !u.is_empty());
    let own = |person: &str| {
        conns
            .iter()
            .find(|c| c.person == person)
            .and_then(|c| c.account_info["urn"].as_str())
            .filter(|u| !u.is_empty())
            .map(str::to_owned)
    };
    let urn = if account == "page" {
        chosen
            .filter(|u| u.starts_with("urn:li:organization:"))
            .map(str::to_owned)
            .or_else(|| {
                author_for(account, conns, post_as, &|_| None)
                    .ok()
                    .map(|x| x.0)
            })
    } else if account == FOUNDER {
        chosen.map(str::to_owned).or_else(|| own(account))
    } else {
        own(account)
    }?;
    let name = holder(&urn, conns, |_| true)
        .map(|x| x.1)
        .unwrap_or_default();
    Some(json!({ "urn": urn, "name": name }))
}

/// Save who each scheduled post goes out as, where it isn't saved yet. The posts already saved stay as they are.
pub fn save_authors(doc: &mut Value, conns: &[LiConn], post_as: Option<&str>) -> bool {
    let mut changed = false;
    for p in doc
        .pointer_mut("/social/posts")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if p["state"] != "scheduled" || saved_author(p).is_some() {
            continue;
        }
        if let Some(a) = author_to_save(p["account"].as_str().unwrap_or(""), conns, post_as) {
            p["postAs"] = a;
            changed = true;
        }
    }
    changed
}

/// Posts scheduled before each one kept its author: they keep today's Post as, saved once. Runs every minute and
/// before Post as changes, so a change never moves a post already approved.
pub async fn keep_authors(db: &PgPool, company: &str) -> Result<bool, sqlx::Error> {
    let conns = li_connections(db, company).await?;
    let post_as = post_as_pref(db, company, &conns).await;
    let mut tx = db.begin().await?;
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'gtm' for update",
    )
    .bind(company)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(mut doc) = doc else { return Ok(false) };
    if !save_authors(&mut doc, &conns, post_as.as_deref()) {
        return Ok(false);
    }
    sqlx::query(
        "update company_state set doc = $2::jsonb, version = version + 1, updated_at = now(), updated_by = 'linkedin'
          where company_id = $1 and key = 'gtm'",
    )
    .bind(company)
    .bind(&doc)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

/// Every company with a scheduled post that has no saved author.
pub async fn keep_all_authors(db: &PgPool) -> Result<(), sqlx::Error> {
    let rows: Vec<String> = sqlx::query_scalar(
        "select distinct s.company_id from company_state s
           cross join lateral jsonb_array_elements(case when jsonb_typeof(s.doc #> '{social,posts}') = 'array' then s.doc #> '{social,posts}' else '[]'::jsonb end) p
          where s.key = 'gtm' and p->>'state' = 'scheduled' and coalesce(p #>> '{postAs,urn}', '') = ''",
    )
    .fetch_all(db)
    .await?;
    for co in rows {
        keep_authors(db, &co).await?;
    }
    Ok(())
}

/// Who a post goes out as, and through whose connection (index into `conns`), or the reason it can't.
pub fn author_for(
    account: &str,
    conns: &[LiConn],
    post_as: Option<&str>,
    name_of: &dyn Fn(&str) -> Option<String>,
) -> Result<(String, String, usize), String> {
    let on: Vec<usize> = (0..conns.len())
        .filter(|&i| conns[i].status == "active" && !conns[i].account_info.is_null())
        .collect();
    let pages = |c: &LiConn| {
        c.account_info["pages"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    let by_urn = |urn: Option<&str>| -> Option<(String, String, usize)> {
        let urn = urn?;
        for &i in &on {
            let info = &conns[i].account_info;
            if info["urn"] == urn {
                return Some((urn.into(), t(&info["name"]), i));
            }
            if let Some(pg) = pages(&conns[i]).iter().find(|x| x["urn"] == urn) {
                return Some((urn.into(), t(&pg["name"]), i));
            }
        }
        None
    };
    let self_of = |i: usize| match conns[i].account_info["urn"]
        .as_str()
        .filter(|s| !s.is_empty())
    {
        Some(u) => Ok((u.to_owned(), t(&conns[i].account_info["name"]), i)),
        None => Err("LinkedIn didn't say who you are · reconnect LinkedIn".to_owned()),
    };
    let not_on = |c: Option<&LiConn>, who: &str| -> Option<String> {
        let c = c?;
        ["expired", "failed", "revoked", "inactive"]
            .contains(&c.status.as_str())
            .then(|| {
                if who == "you" {
                    "LinkedIn needs reconnecting · Connections".to_owned()
                } else {
                    format!("{who}'s LinkedIn needs reconnecting · People")
                }
            })
    };
    if account == "page" {
        let saved = post_as.filter(|u| u.starts_with("urn:li:organization:"));
        if let Some(c) = by_urn(saved) {
            return Ok(c);
        }
        if on.is_empty() {
            return Err(not_on(conns.first(), "you")
                .unwrap_or_else(|| "Connect LinkedIn to post · Connections".into()));
        }
        // Never another page than the chosen one: it could be another brand.
        if saved.is_some() {
            return Err(PAGE_GONE.into());
        }
        let mut all: Vec<(String, String, usize)> = vec![];
        for &i in &on {
            for pg in pages(&conns[i]) {
                let urn = t(&pg["urn"]);
                if !urn.is_empty() && all.iter().all(|x| x.0 != urn) {
                    all.push((urn, t(&pg["name"]), i));
                }
            }
        }
        if all.len() > 1 {
            let names: Vec<String> = all.into_iter().map(|x| x.1).collect();
            return Err(format!(
                "Which company page? {} · choose Post as in Connections",
                names.join(", ")
            ));
        }
        if let Some(only) = all.pop() {
            return Ok(only);
        }
        let names: Vec<String> = on
            .iter()
            .map(|&i| t(&conns[i].account_info["name"]))
            .collect();
        return Err(format!(
            "{} {} manage a company page on LinkedIn · post it as a person",
            names.join(", "),
            if on.len() == 1 { "doesn't" } else { "don't" }
        ));
    }
    if account == FOUNDER {
        if let Some(c) = by_urn(post_as) {
            return Ok(c);
        }
        let f = conns.iter().position(|c| c.person == FOUNDER);
        if let Some(i) = f.filter(|&i| conns[i].status == "active") {
            // A choice that isn't there any more is asked about, never swapped for the person's own profile.
            if post_as.is_some_and(|u| !u.is_empty()) {
                return Err(PAGE_GONE.into());
            }
            return self_of(i);
        }
        return Err(not_on(f.map(|i| &conns[i]), "you")
            .unwrap_or_else(|| "Connect LinkedIn to post · Connections".into()));
    }
    let mate = conns.iter().position(|c| c.person == account);
    if let Some(i) = mate.filter(|&i| conns[i].status == "active") {
        return self_of(i);
    }
    let nm = mate
        .map(|i| conns[i].name.clone())
        .filter(|n| !n.is_empty())
        .or_else(|| name_of(account))
        .unwrap_or_else(|| "This teammate".into());
    Err(not_on(mate.map(|i| &conns[i]), &nm).unwrap_or_else(|| {
        format!("{nm} hasn't connected LinkedIn · send them a connect link from People")
    }))
}

static LITTLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\\|{}@\[\]()<>#*_~]").expect("re"));
/// LinkedIn's "little text": these characters must be escaped or the post is cut off at the first one.
pub fn escape_little_text(s: &str) -> String {
    LITTLE
        .replace_all(s, |c: &regex::Captures| format!("\\{}", &c[0]))
        .into_owned()
}
pub fn post_url_for(urn: Option<&str>) -> Option<String> {
    urn.map(|u| format!("https://www.linkedin.com/feed/update/{u}/"))
}
static URN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"urn:li:(?:share|ugcPost|activity):[\w-]+").expect("re"));
fn find_urn(d: &Value) -> Option<String> {
    let direct = [
        &d["id"],
        &d["urn"],
        &d["x-restli-id"],
        &d["response_data"]["id"],
        &d["response_headers"]["x-restli-id"],
        &d["headers"]["x-restli-id"],
    ];
    direct
        .iter()
        .filter_map(|x| x.as_str())
        .find(|x| x.starts_with("urn:li:"))
        .map(str::to_owned)
        .or_else(|| URN.find(&d.to_string()).map(|m| m.as_str().to_owned()))
}

/// LinkedIn's errors → a few plain words for the customer.
pub fn plain(msg: &str) -> String {
    let m = msg.to_lowercase();
    let has = |re: &str| Regex::new(re).expect("re").is_match(&m);
    if has(r"401|unauthori[sz]ed|expired|invalid.?token|revoked") {
        return "LinkedIn signed you out · reconnect LinkedIn".into();
    }
    if has(r"403|permission|access_denied|not enough permissions|scope") {
        return "LinkedIn didn't allow posting there · reconnect LinkedIn and allow posting".into();
    }
    if has(r"429|rate|throttl|too many") {
        return "LinkedIn is busy · try again in a few minutes".into();
    }
    if has("duplicate") {
        return "LinkedIn says this post is a duplicate".into();
    }
    if has(r"timeout|timed out|fetch failed|econn|5\d\d") {
        return "LinkedIn didn't answer · try again".into();
    }
    "LinkedIn turned it down · try again".into()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub post_id: String,
    pub ok: bool,
    pub urn: Option<String>,
    pub url: Option<String>,
    pub as_name: String,
    pub as_urn: Option<String>,
    pub note: Option<String>,
    pub reason: String,
    /// LinkedIn's own words (kept for Admin next to the plain reason; never on the customer's screens).
    pub raw: Option<String>,
    /// LinkedIn refused the sign-in (401): the connection (person, account) to mark refused now.
    pub refused: Option<(String, Option<String>)>,
}
impl Outcome {
    pub fn fail(post_id: &str, reason: impl Into<String>) -> Self {
        Self {
            post_id: post_id.into(),
            ok: false,
            urn: None,
            url: None,
            as_name: String::new(),
            as_urn: None,
            note: None,
            reason: reason.into(),
            raw: None,
            refused: None,
        }
    }
    pub fn posted(post_id: &str, urn: Option<String>, url: Option<String>, as_name: &str) -> Self {
        Self {
            ok: true,
            urn,
            url,
            as_name: as_name.into(),
            ..Self::fail(post_id, "")
        }
    }
}

const DRAWN: &str = "drawn in the browser";

/// External-action kinds: the post, and its first comment.
pub const POST_KIND: &str = "linkedin.post";
pub const COMMENT_KIND: &str = "linkedin.comment";
/// A post that may already be on LinkedIn: never posted again until the person checks.
pub const UNSURE: &str = "Not sure it went out · check LinkedIn, then say what happened on its Work card before posting again";

/// A LinkedIn error ("<status> <words>"): a 4xx is a definite no; a 5xx, a lost answer or anything unknown is unsure.
/// Problems before any call (no connection, no key) carry no status: nothing reached LinkedIn.
pub fn fail_of(e: &str) -> effects::Fail {
    match e
        .split_whitespace()
        .next()
        .and_then(|w| w.parse::<u16>().ok())
    {
        Some(st) => effects::Fail::from_http(st, e),
        None => effects::Fail::Refused(e.into()),
    }
}
/// A post that carries a picture (an infographic, a creative, or an image/carousel post).
fn wants_picture(p: &Value) -> bool {
    (js::truthy(&p["infographicId"]) && !js::truthy(&p["igOff"]))
        || js::truthy(&p["creativeId"])
        || p["kind"] == "image"
        || p["kind"] == "carousel"
}

/// The picture(s) a post carries: the infographic's slides (made on the server), or None when it was drawn in the
/// browser.
pub enum Pictures {
    Drawn,
    Files(Vec<(Vec<u8>, String, String)>),
}
/// Pictures LinkedIn takes in one post made by an app.
pub const MAX_PICTURES: usize = 20;
const TOO_MANY: &str = "too many pictures";
const PICTURE_CHANGED: &str = "picture changed";

/// The keys of the picture showing now on the post's infographic (its current version).
pub fn current_keys(doc: &Value, p: &Value) -> Vec<String> {
    let ig = p["infographicId"]
        .as_str()
        .filter(|x| !x.is_empty())
        .and_then(|id| {
            doc["social"]["infographics"]
                .as_array()?
                .iter()
                .find(|x| x["id"] == id)
        });
    let ver = ig.and_then(|ig| {
        let vs = ig["versions"].as_array()?;
        let cur = ig["cur"].as_f64().unwrap_or(vs.len() as f64 - 1.);
        vs.get(cur as usize).filter(|_| cur >= 0.)
    });
    keys_of(ver.map_or(&Value::Null, |v| &v["keys"]))
}
fn keys_of(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|k| k.as_str().map(str::to_owned))
        .collect()
}

async fn pictures(s: &Social, company: &str, doc: &Value, p: &Value) -> Result<Pictures, String> {
    // The picture kept at approval; posts approved before it was kept go out with the current one.
    let kept = &p["picture"];
    let keys = if kept.is_object() {
        if kept["ig"] != p["infographicId"] {
            return Err(PICTURE_CHANGED.into());
        }
        keys_of(&kept["keys"])
    } else {
        current_keys(doc, p)
    };
    if keys.is_empty() {
        return Ok(Pictures::Drawn);
    }
    if keys.len() > MAX_PICTURES {
        return Err(TOO_MANY.into());
    }
    let mut out = vec![];
    for (i, k) in keys.iter().enumerate() {
        let bytes = crate::infographics::read_company_image(&s.files, company, k)
            .await
            .ok_or(format!("picture missing: {k}"))?;
        let ext = k.rsplit('.').next().unwrap_or("png");
        out.push((
            bytes,
            format!("slide-{}.{ext}", i + 1),
            if ext == "jpg" {
                "image/jpeg".into()
            } else {
                format!("image/{ext}")
            },
        ));
    }
    Ok(Pictures::Files(out))
}

/// Publish one post. Never fails: every problem becomes a plain reason.
pub async fn publish_one(
    s: &Social,
    company: &str,
    doc: &Value,
    p: &Value,
    conns: &[LiConn],
    post_as: Option<&str>,
) -> Outcome {
    let id = p["id"].as_str().unwrap_or("");
    let people = doc["social"]["people"].clone();
    let name_of = move |pid: &str| {
        people
            .as_array()
            .and_then(|a| a.iter().find(|x| x["id"] == pid))
            .and_then(|x| x["name"].as_str().map(str::to_owned))
    };
    let (urn, name, i) = match author_of_post(p, conns, post_as, &name_of) {
        Ok(w) => w,
        Err(e) => return Outcome::fail(id, e),
    };
    if p["kind"] == "poll" {
        return Outcome::fail(
            id,
            "Polls can't be posted for you yet · post this one on LinkedIn",
        );
    }
    let text = js::trim(&t(&p["text"])).to_owned();
    if text.is_empty() {
        return Outcome::fail(id, "The post has no text");
    }
    let n = crate::write::len16(&text);
    if n > MAX {
        return Outcome::fail(
            id,
            format!(
                "Too long for LinkedIn ({} of {} characters)",
                js::locale(n as f64),
                js::locale(MAX as f64)
            ),
        );
    }
    let c = s.linkedin.client(company, &conns[i]);
    // One claim per post and approved content before anything reaches LinkedIn: a retry, another window or
    // a restart finds it and never posts twice. An unsure end (a lost answer, a 5xx) stays unsure until the person
    // says what happened on its Work card; nothing posts it again on its own.
    let mut approved = json!({
        "text": text, "account": p["account"], "kind": p["kind"], "infographicId": p["infographicId"],
        "igOff": p["igOff"], "creativeId": p["creativeId"], "postAs": saved_author(p).map(|a| a.0).or(post_as), "urn": urn,
    });
    if p["picture"].is_object() {
        approved["picture"] = p["picture"].clone();
    }
    let rev = effects::Key::content_revision(&approved);
    let key = effects::Key::new(company, POST_KIND, id, &rev);
    match effects::open_for(&s.db, company, POST_KIND, id).await {
        Ok(Some(o)) if o.state == "uncertain" => return Outcome::fail(id, UNSURE),
        Ok(_) => {}
        Err(e) => {
            return Outcome::fail(
                id,
                format!("Couldn't check it first ({e}) · nothing was posted"),
            );
        }
    }
    let what = format!("LinkedIn post as {name}: {}", js::slice(&text, 60));
    let ticket = match effects::claim(
        &s.db,
        &key,
        &effects::Who::approval(None, format!("post:{id}")),
        &what,
        &json!({ "text": text, "author": urn }),
    )
    .await
    {
        Ok(effects::Claim::Go(t)) => t,
        Ok(effects::Claim::Done(saved)) => {
            let urn_saved = saved.result_id.clone();
            return Outcome {
                url: post_url_for(urn_saved.as_deref()),
                urn: urn_saved,
                as_urn: Some(urn),
                ..Outcome::posted(id, None, None, &name)
            };
        }
        Ok(effects::Claim::Busy(_)) => return Outcome::fail(id, "It's going out right now"),
        Ok(effects::Claim::Uncertain(_)) => return Outcome::fail(id, UNSURE),
        Err(e) => {
            return Outcome::fail(
                id,
                format!("Couldn't check it first ({e}) · nothing was posted"),
            );
        }
    };
    let refuse = |why: &str| {
        let t = ticket.clone();
        let db = s.db.clone();
        let why = why.to_owned();
        async move {
            let _ = effects::failed(&db, &t, &effects::Fail::Refused(why)).await;
        }
    };
    let mut images: Vec<Value> = vec![];
    let mut note: Option<String> = None;
    // A post approved with a picture goes out with it or not at all: a text-only post is not what was approved.
    if wants_picture(p) {
        let r: Result<(), String> = async {
            match pictures(s, company, doc, p).await? {
                Pictures::Drawn => return Err(DRAWN.into()),
                Pictures::Files(f) => {
                    for (bytes, name, mime) in f {
                        images.push(c.upload_image(bytes, name, mime, urn.clone()).await?);
                    }
                }
            }
            Ok(())
        }
        .await;
        if let Err(e) = r {
            eprintln!("LinkedIn picture: {e}");
            refuse(&e).await;
            return Outcome::fail(
                id,
                match e.as_str() {
                    DRAWN => {
                        "Its picture isn't saved for posting · nothing was posted. Download it and post it yourself, or take the picture off and approve again"
                    }
                    PICTURE_CHANGED => {
                        "Its picture changed after you approved it · nothing was posted. Look at it and approve again"
                    }
                    TOO_MANY => {
                        "LinkedIn takes up to 20 pictures from an app · nothing was posted. Download the PDF and post it yourself, or make it shorter"
                    }
                    _ => {
                        "Its picture couldn't be uploaded · nothing was posted. Post again, or take the picture off and approve again"
                    }
                },
            );
        }
        if images.is_empty() {
            refuse("no picture").await;
            return Outcome::fail(
                id,
                "Its picture couldn't be uploaded · nothing was posted. Post again, or take the picture off and approve again",
            );
        }
    }
    let mut args = json!({
        "author": urn, "commentary": escape_little_text(&text), "visibility": "PUBLIC", "lifecycleState": "PUBLISHED",
        "distribution": { "feedDistribution": "MAIN_FEED", "targetEntities": [], "thirdPartyDistributionChannels": [] },
    });
    if !images.is_empty() {
        args["images"] = json!(images);
    }
    let post_urn = match c.execute(slug::POST, args).await {
        Ok(d) => {
            let u = find_urn(&d);
            if let Err(e) = effects::done(
                &s.db,
                &ticket,
                u.as_deref(),
                &json!({ "urn": u, "url": post_url_for(u.as_deref()) }),
            )
            .await
            {
                eprintln!("LinkedIn post {id}: posted, but its record wasn't saved ({e})");
            }
            u
        }
        Err(e) => {
            let f = fail_of(&e);
            let _ = effects::failed(&s.db, &ticket, &f).await;
            if f.is_uncertain() {
                return Outcome {
                    raw: Some(e.clone()),
                    ..Outcome::fail(id, UNSURE)
                };
            }
            // A refused sign-in shows on the connection now (and emails once), not at the next hourly ask.
            let refused = crate::connections::linkedin_health::refused_msg(&e);
            return Outcome {
                raw: Some(e.clone()),
                refused: refused.then(|| (conns[i].person.clone(), conns[i].account_id.clone())),
                ..Outcome::fail(
                    id,
                    if refused {
                        crate::connections::linkedin_health::refusal_line(
                            &chrono::Utc::now()
                                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                        )
                    } else {
                        plain(&e)
                    },
                )
            };
        }
    };
    let first = js::trim(&t(&p["firstComment"])).to_owned();
    if !first.is_empty()
        && let Some(u) = &post_urn
    {
        // The first comment is its own external action, claimed on its own: never added twice.
        let a = json!({ "actor": urn, "object": u, "target_urn": u, "message": { "text": first } });
        let ck = effects::Key::new(company, COMMENT_KIND, id, u.as_str());
        let said = match effects::claim(
            &s.db,
            &ck,
            &effects::Who::approval(None, format!("post:{id}")),
            &format!(
                "First comment on the LinkedIn post: {}",
                js::slice(&first, 60)
            ),
            &a,
        )
        .await
        {
            Ok(effects::Claim::Go(t)) => match c.execute(slug::COMMENT, a).await {
                Ok(d) => {
                    let _ = effects::done(&s.db, &t, find_urn(&d).as_deref(), &d).await;
                    None
                }
                Err(e) => {
                    let f = fail_of(&e);
                    let _ = effects::failed(&s.db, &t, &f).await;
                    Some(if f.is_uncertain() {
                        "the first comment may not have been added: check before adding it"
                    } else {
                        "the first comment couldn't be added"
                    })
                }
            },
            Ok(effects::Claim::Done(_)) => None,
            _ => Some("the first comment may not have been added: check before adding it"),
        };
        if let Some(line) = said {
            note = Some(match note {
                Some(n) => format!("{n}; {line}"),
                None => line.into(),
            });
        }
    }
    Outcome {
        url: post_url_for(post_urn.as_deref()),
        urn: post_urn,
        as_urn: Some(urn),
        note,
        ..Outcome::posted(id, None, None, &name)
    }
}

/// "Dec 3, 9:05 AM" (en-US, UTC).
/// History times are ISO; the browser shows them in the person's own time.
fn stamp(now: chrono::DateTime<chrono::Utc>) -> String {
    now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// Put an outcome on the post in the document. False when nothing changed.
pub fn apply_outcome(doc: &mut Value, o: &Outcome, now: chrono::DateTime<chrono::Utc>) -> bool {
    let Some(p) = doc["social"]["posts"]
        .as_array_mut()
        .and_then(|a| a.iter_mut().find(|x| x["id"] == o.post_id.as_str()))
    else {
        return false;
    };
    let Some(p) = p.as_object_mut() else {
        return false;
    };
    if p.get("log").is_none_or(Value::is_null) {
        p.insert("log".into(), json!([]));
    }
    let line = if o.ok {
        if p.get("state").is_some_and(|s| s == "posted")
            && p.get("postUrn").and_then(Value::as_str) == o.urn.as_deref()
        {
            return false;
        }
        p.insert("state".into(), json!("posted"));
        p.insert("postedAt".into(), json!(now.format("%Y-%m-%d").to_string()));
        p.insert("postedAs".into(), json!(o.as_name));
        p.shift_remove("failed");
        if let Some(u) = &o.urn {
            p.insert("postUrn".into(), json!(u));
        }
        if let Some(u) = &o.url {
            p.insert("postUrl".into(), json!(u));
        }
        format!(
            "Posted on LinkedIn as {}{}",
            o.as_name,
            o.note
                .as_ref()
                .map(|n| format!(" · {n}"))
                .unwrap_or_default()
        )
    } else {
        if p.get("state").is_none_or(|s| s != "scheduled") {
            return false;
        }
        p.insert("state".into(), json!("review"));
        p.insert(
            "failed".into(),
            json!({ "reason": o.reason, "at": now.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string() }),
        );
        format!("Couldn't post: {}", o.reason)
    };
    if let Some(log) = p.get_mut("log").and_then(Value::as_array_mut) {
        log.insert(0, json!({ "at": stamp(now), "text": line }));
    }
    true
}

async fn save_outcomes(
    db: &PgPool,
    company: &str,
    outcomes: &[Outcome],
    now: chrono::DateTime<chrono::Utc>,
) -> Result<(), sqlx::Error> {
    for _ in 0..4 {
        if outcomes.is_empty() {
            return Ok(());
        }
        let r: Option<(Value, i32)> = sqlx::query_as(
            "select doc, version from company_state where company_id = $1 and key = 'gtm'",
        )
        .bind(company)
        .fetch_optional(db)
        .await?;
        let Some((mut doc, version)) = r else {
            return Ok(());
        };
        let mut changed = false;
        for o in outcomes {
            changed = apply_outcome(&mut doc, o, now) || changed;
        }
        if !changed {
            return Ok(());
        }
        let saved = sqlx::query(
            "update company_state set doc = $2::jsonb, version = version + 1, updated_at = now(), updated_by = 'linkedin'
             where company_id = $1 and key = 'gtm' and version = $3 returning version",
        )
        .bind(company)
        .bind(&doc)
        .bind(version)
        .fetch_optional(db)
        .await?;
        if saved.is_some() {
            return Ok(());
        }
    }
    Ok(())
}

fn slot_ms(p: &Value) -> Option<i64> {
    p["slot"]
        .as_str()
        .and_then(js::parse_date)
        .map(|t| t as i64)
}

/// Unschedule's answer.
#[derive(Debug, PartialEq, Eq)]
pub enum Unscheduled {
    /// Back in drafts; the document's new version.
    Done(i32),
    /// It's going out right now (or already went): nothing changed.
    Posting,
    /// No such post, or it isn't scheduled or ready.
    NotScheduled,
}

/// Take a post off the schedule (or a ready page post back to drafts) in the stored document, at once: the worker
/// never posts it after this returns `Done`. Holds the document's row while it checks that the post isn't being
/// posted, so it can't cross the worker's claim (see `still_scheduled`).
pub async fn unschedule(
    db: &PgPool,
    company: &str,
    post_id: &str,
    by: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Unscheduled, sqlx::Error> {
    let mut tx = db.begin().await?;
    let row: Option<(Value, i32)> = sqlx::query_as(
        "select doc, version from company_state where company_id = $1 and key = 'gtm' for update",
    )
    .bind(company)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((mut doc, _)) = row else {
        return Ok(Unscheduled::NotScheduled);
    };
    let posting: Option<String> = sqlx::query_scalar(
        "select status from social_publishes where company_id = $1 and post_id = $2 and status in ('posting', 'posted')",
    )
    .bind(company)
    .bind(post_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(p) = doc["social"]["posts"]
        .as_array_mut()
        .and_then(|a| a.iter_mut().find(|x| x["id"] == post_id))
    else {
        return Ok(Unscheduled::NotScheduled);
    };
    let was = p["state"].as_str().unwrap_or("").to_owned();
    if was != "scheduled" && was != "ready" {
        return Ok(Unscheduled::NotScheduled);
    }
    if was == "scheduled" && posting.is_some() {
        return Ok(Unscheduled::Posting);
    }
    p["state"] = json!("review");
    if !p["log"].is_array() {
        p["log"] = json!([]);
    }
    let line = if was == "ready" {
        "Back to drafts".to_owned()
    } else {
        format!("Taken off the schedule by {by}")
    };
    if let Some(log) = p["log"].as_array_mut() {
        log.insert(0, json!({ "at": stamp(now), "text": line }));
    }
    let v: i32 = sqlx::query_scalar(
        "update company_state set doc = $2::jsonb, version = version + 1, updated_at = now(), updated_by = $3
         where company_id = $1 and key = 'gtm' returning version",
    )
    .bind(company)
    .bind(&doc)
    .bind(by)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Unscheduled::Done(v))
}

/// The company's document and one post in it, if that post is still scheduled (read under a share lock, so an
/// Unschedule being saved finishes first).
async fn still_scheduled(
    db: &PgPool,
    company: &str,
    id: &str,
) -> Result<Option<(Value, Value)>, sqlx::Error> {
    let mut tx = db.begin().await?;
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'gtm' for share",
    )
    .bind(company)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some(doc) = doc else { return Ok(None) };
    let p = doc["social"]["posts"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["id"] == id))
        .filter(|x| x["state"] == "scheduled")
        .cloned();
    Ok(p.map(|p| (doc, p)))
}

/// One workspace: publish every due scheduled post.
pub async fn publish_due(
    s: &Social,
    company: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Vec<Outcome>, sqlx::Error> {
    keep_authors(&s.db, company).await?;
    let doc: Option<Value> =
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'gtm'")
            .bind(company)
            .fetch_optional(&s.db)
            .await?;
    let doc = doc.unwrap_or(Value::Null);
    let now_ms = now.timestamp_millis();
    let due: Vec<&Value> = doc["social"]["posts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| {
            p["state"] == "scheduled"
                && js::truthy(&p["slot"])
                && slot_ms(p).is_some_and(|t| t <= now_ms)
        })
        .collect();
    if due.is_empty() {
        return Ok(vec![]);
    }
    let conns = li_connections(&s.db, company).await?;
    let post_as = post_as_pref(&s.db, company, &conns).await;
    let mut outcomes = vec![];
    for p in due {
        let id = p["id"].as_str().unwrap_or("");
        // Claim it: a new row, or a failed one being posted again. A row already posted is just written back.
        let claim: Option<String> = sqlx::query_scalar(
            "insert into social_publishes (company_id, post_id, status) values ($1, $2, 'posting')
             on conflict (company_id, post_id) do update set status = 'posting', attempts = social_publishes.attempts + 1, at = now(), error = null
               where social_publishes.status = 'failed' returning status",
        )
        .bind(company)
        .bind(id)
        .fetch_optional(&s.db)
        .await?;
        if claim.is_none() {
            let prev: Option<PrevRow> = sqlx::query_as(
                "select status, post_urn, post_url, at from social_publishes where company_id = $1 and post_id = $2",
            )
            .bind(company)
            .bind(id)
            .fetch_optional(&s.db)
            .await?;
            match prev {
                Some((st, urn, url, _)) if st == "posted" => {
                    outcomes.push(Outcome::posted(
                        id,
                        urn,
                        url,
                        p["postedAs"].as_str().unwrap_or("you"),
                    ));
                }
                Some((st, _, _, at))
                    if st == "posting" && now_ms - at.timestamp_millis() > 10 * 60_000 =>
                {
                    sqlx::query("update social_publishes set status = 'failed', error = 'unsure' where company_id = $1 and post_id = $2")
                        .bind(company)
                        .bind(id)
                        .execute(&s.db)
                        .await?;
                    // Its claim is unsure too (a Work card asks the person): a later retry never posts it again.
                    if let Some(open) = effects::open_for(&s.db, company, POST_KIND, id).await?
                        && open.state == "claimed"
                    {
                        let t = effects::Ticket {
                            id: open.id,
                            company: company.into(),
                            kind: POST_KIND.into(),
                            idem: open.idem,
                            tries: 1,
                            what: String::new(),
                        };
                        effects::uncertain(&s.db, &t, "The app stopped while this was posting.")
                            .await?;
                    }
                    outcomes.push(Outcome::fail(id, UNSURE));
                }
                _ => {}
            }
            continue;
        }
        // Read the post again now it's claimed: an Unschedule (or an edit) saved since the list was read wins. The
        // read waits for an Unschedule in flight (it holds the row), and an Unschedule after the claim is refused.
        let fresh = match still_scheduled(&s.db, company, id).await? {
            Some(f) => f,
            None => {
                sqlx::query("update social_publishes set status = 'failed', error = 'unscheduled' where company_id = $1 and post_id = $2")
                    .bind(company)
                    .bind(id)
                    .execute(&s.db)
                    .await?;
                continue;
            }
        };
        let (doc, p) = (&fresh.0, &fresh.1);
        let slot = slot_ms(p).unwrap_or(now_ms);
        let o = if now_ms - slot > LATE_MS {
            let at = js::iso(slot as f64).unwrap_or_default();
            Outcome::fail(
                id,
                format!(
                    "Missed its time ({} UTC) · post it now or pick a new time",
                    at[..16.min(at.len())].replace('T', " ")
                ),
            )
        } else {
            publish_one(s, company, doc, p, &conns, post_as.as_deref()).await
        };
        sqlx::query(
            "update social_publishes set status = $3, post_urn = $4, post_url = $5, author_urn = $6, error = $7, at = now() where company_id = $1 and post_id = $2",
        )
        .bind(company)
        .bind(id)
        .bind(if o.ok { "posted" } else { "failed" })
        .bind(&o.urn)
        .bind(&o.url)
        .bind(&o.as_urn)
        .bind((!o.ok).then(|| {
            let e = match &o.raw {
                Some(r) => format!("{} | LinkedIn: {r}", o.reason),
                None => o.reason.clone(),
            };
            js::slice(&e, 600)
        }))
        .execute(&s.db)
        .await?;
        if !o.ok
            && let Some((person, account)) = &o.refused
            && let Some(c) = conns
                .iter()
                .find(|x| &x.person == person && &x.account_id == account)
        {
            let cs = crate::connections::Conns::new(
                s.db.clone(),
                &gtm_connections::composio::Client::base_from_env(),
                &std::env::var("APP_URL").unwrap_or_else(|_| "http://localhost:3300".into()),
            );
            let who = crate::connections::linkedin_health::Who {
                company,
                person,
                account: account.as_deref(),
            };
            crate::connections::linkedin_health::mark_refused(
                &cs,
                &who,
                o.raw.as_deref().unwrap_or(""),
                &c.account_info,
            )
            .await;
        }
        outcomes.push(o);
    }
    save_outcomes(&s.db, company, &outcomes, now).await?;
    Ok(outcomes)
}

/// The worker's minute: every live workspace with a scheduled post that is due.
pub async fn tick_publish(s: &Social) -> Result<usize, sqlx::Error> {
    let rows: Vec<String> = sqlx::query_scalar(crate::platform::DUE_POSTS_SQL)
        .fetch_all(&s.db)
        .await?;
    let mut n = 0;
    for co in rows {
        match publish_due(s, &co, chrono::Utc::now()).await {
            Ok(o) => n += o.len(),
            Err(e) => eprintln!("LinkedIn publish {co}: {e}"),
        }
    }
    Ok(n)
}

// ---- the real client: LinkedIn's REST API through Composio's proxy, as the person's connected account -------------
const API: &str = "https://api.linkedin.com";
fn li_version() -> String {
    std::env::var("LINKEDIN_API_VERSION")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "202610".into())
}
pub struct Composio {
    pub db: PgPool,
    pub base: String,
}
struct ComposioLinkedIn {
    db: PgPool,
    base: String,
    company: String,
    user: String,
    account: Option<String>,
}
impl LinkedInFor for Composio {
    fn client(&self, company: &str, conn: &LiConn) -> Arc<dyn LinkedIn> {
        Arc::new(ComposioLinkedIn {
            db: self.db.clone(),
            base: self.base.clone(),
            company: company.into(),
            user: conn.user.clone(),
            account: conn.account_id.clone(),
        })
    }
}
impl ComposioLinkedIn {
    async fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        rest: bool,
    ) -> Result<Value, String> {
        let key = gtm_connections::keys::for_company(&self.db, &self.company)
            .await
            .map_err(|e| e.to_string())?
            .ok_or("Connections aren't set up yet")?;
        let account = self.account.as_deref().ok_or("401 not connected")?;
        let mut req = json!({ "endpoint": format!("{API}{path}"), "method": method, "connected_account_id": account, "user_id": self.user });
        if let Some(b) = body {
            req["body"] = b;
        }
        if rest {
            req["parameters"] = json!([
                { "type": "header", "name": "LinkedIn-Version", "value": li_version() },
                { "type": "header", "name": "X-Restli-Protocol-Version", "value": "2.0.0" },
            ]);
        }
        let c = gtm_connections::composio::Client::new(&self.base, &key.value);
        let (ok, http, j) = c
            .request(
                "POST",
                "v3",
                "/tools/execute/proxy",
                Some(&req),
                std::time::Duration::from_secs(90),
            )
            .await
            .map_err(|e| format!("502 {e}"))?;
        let status = j["status"].as_u64().map_or(http, |s| s as u16);
        if !ok || status >= 400 {
            let detail = if j["data"].is_null() {
                &j["error"]
            } else {
                &j["data"]
            };
            return Err(format!("{status} {}", js::slice(&detail.to_string(), 300)));
        }
        Ok(j)
    }
}
impl LinkedIn for ComposioLinkedIn {
    fn execute<'a>(&'a self, slug: &'a str, a: Value) -> BoxFut<'a, Result<Value, String>> {
        Box::pin(async move {
            match slug {
                slug::ME => {
                    Ok(self.call("GET", "/v2/userinfo", None, false).await?["data"].clone())
                }
                slug::POST => {
                    let images = a["images"].as_array().cloned().unwrap_or_default();
                    let mut body = a.clone();
                    if let Some(o) = body.as_object_mut() {
                        o.shift_remove("images");
                        match images.len() {
                            0 => {}
                            1 => {
                                o.insert(
                                    "content".into(),
                                    json!({ "media": { "id": images[0]["id"] } }),
                                );
                            }
                            _ => {
                                let ids: Vec<Value> =
                                    images.iter().map(|x| json!({ "id": x["id"] })).collect();
                                o.insert(
                                    "content".into(),
                                    json!({ "multiImage": { "images": ids } }),
                                );
                            }
                        }
                        o.insert("isReshareDisabledByAuthor".into(), json!(false));
                    }
                    self.call("POST", "/rest/posts", Some(body), true).await
                }
                slug::COMMENT => {
                    let path = format!(
                        "/rest/socialActions/{}/comments",
                        gtm_connections::composio::enc(&t(&a["object"]))
                    );
                    let body = json!({ "actor": a["actor"], "object": a["object"], "message": a["message"] });
                    Ok(self.call("POST", &path, Some(body), true).await?["data"].clone())
                }
                other => Err(format!("Unknown LinkedIn call {other}")),
            }
        })
    }
    /// Composio keeps the person's token, so the picture goes through Composio's own upload: the bytes to Composio's storage (a presigned PUT), then its LinkedIn upload-image action as this
    /// connection, which answers with LinkedIn's image URN. A failure stops the post (nothing goes out).
    fn upload_image<'a>(
        &'a self,
        bytes: Vec<u8>,
        name: String,
        mimetype: String,
        owner: String,
    ) -> BoxFut<'a, Result<Value, String>> {
        Box::pin(async move {
            use md5::Digest as _;
            let key = gtm_connections::keys::for_company(&self.db, &self.company)
                .await
                .map_err(|e| e.to_string())?
                .ok_or("Connections aren't set up yet")?;
            let account = self.account.as_deref().ok_or("401 not connected")?;
            let c = gtm_connections::composio::Client::new(&self.base, &key.value);
            let md5 = gtm_auth::compat::hex(&md5::Md5::digest(&bytes));
            let req = json!({ "toolkit_slug": "linkedin", "tool_slug": slug::UPLOAD_IMAGE, "filename": name, "mimetype": mimetype, "md5": md5 });
            let up = c
                .api("POST", "v3", "/files/upload/request", Some(&req))
                .await
                .map_err(|e| format!("502 {e:?}"))?;
            let (Some(s3key), Some(url)) = (
                up["key"].as_str(),
                up["new_presigned_url"]
                    .as_str()
                    .or_else(|| up["newPresignedUrl"].as_str()),
            ) else {
                return Err("502 no upload address came back".into());
            };
            let mut put = gtm_providers::http()
                .put(url)
                .header("content-type", &mimetype)
                .timeout(std::time::Duration::from_secs(90))
                .body(bytes);
            if up["metadata"]["storage_backend"] == "azure_blob_storage" {
                put = put.header("x-ms-blob-type", "BlockBlob");
            }
            let r = put.send().await.map_err(|e| format!("502 {e}"))?;
            if !r.status().is_success() {
                return Err(format!("{} picture upload refused", r.status().as_u16()));
            }
            let exec = json!({ "connected_account_id": account, "user_id": self.user, "arguments": { "owner": owner, "file": { "name": name, "mimetype": mimetype, "s3key": s3key } } });
            let (ok, http, j) = c
                .request(
                    "POST",
                    "v3",
                    &format!("/tools/execute/{}", slug::UPLOAD_IMAGE),
                    Some(&exec),
                    std::time::Duration::from_secs(90),
                )
                .await
                .map_err(|e| format!("502 {e}"))?;
            if !ok || j["successful"] == json!(false) {
                return Err(format!(
                    "{http} {}",
                    js::slice(&j["error"].to_string(), 300)
                ));
            }
            // The image URN, wherever the action puts it.
            let d = &j["data"];
            let urn = [
                &d["image"],
                &d["image_urn"],
                &d["imageUrn"],
                &d["urn"],
                &d["id"],
                &d["value"]["image"],
                &d["response_data"]["image"],
            ]
            .into_iter()
            .find_map(|v| v.as_str().filter(|s| s.starts_with("urn:li:")))
            .ok_or("502 no image came back")?;
            Ok(json!({ "name": name, "mimetype": mimetype, "id": urn }))
        })
    }
}
