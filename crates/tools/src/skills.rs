//! Skills (Node `pipeline/skills.ts`): step-by-step jobs in Claude Code's SKILL.md format. Ours ship inside the binary
//! (`plugin/gtm-engineers/skills`, the same files the Claude Code plugin installs); a company's own are saved and
//! versioned, and win over ours of the same name.

use crate::Ctx;
use regex::Regex;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use std::{collections::BTreeMap, sync::LazyLock};

pub const NAMES: &[&str] = &["skills_list", "skill_get", "skill_save"];

#[derive(rust_embed::RustEmbed)]
#[folder = "../../plugin/gtm-engineers/skills"]
struct Ours;

pub struct Parsed {
    pub name: String,
    pub description: String,
    pub body: String,
}

static DOC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^---\s*\n([\s\S]*?)\n---\s*\n?([\s\S]*)$").expect("re"));
static LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([a-zA-Z_-]+):\s*(.*)$").expect("re"));
static SLUG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9-]{1,48}$").expect("re"));

/// Front matter (name, description) and the steps.
pub fn parse(md: &str) -> Result<Parsed, String> {
    let md = md.replace("\r\n", "\n");
    let c = DOC
        .captures(md.trim())
        .ok_or("A skill starts with --- name: … description: … ---, then the steps")?;
    let mut fm: BTreeMap<String, String> = BTreeMap::new();
    // A value on the lines below its key (`description: >`): joined into one line.
    let mut folded: Option<String> = None;
    for l in c[1].split('\n') {
        if let Some(k) = &folded
            && l.starts_with([' ', '\t'])
        {
            let v = fm.entry(k.clone()).or_default();
            if !v.is_empty() {
                v.push(' ');
            }
            v.push_str(l.trim());
            continue;
        }
        folded = None;
        if let Some(x) = LINE.captures(l) {
            if matches!(x[2].trim(), "" | ">" | ">-" | ">+" | "|" | "|-" | "|+") {
                folded = Some(x[1].to_lowercase());
                fm.insert(x[1].to_lowercase(), String::new());
                continue;
            }
            let v = x[2].trim();
            let v = v.strip_prefix(['"', '\'']).unwrap_or(v);
            let v = v.strip_suffix(['"', '\'']).unwrap_or(v);
            fm.insert(x[1].to_lowercase(), v.to_owned());
        }
    }
    let name = fm.get("name").map_or("", |s| s.trim()).to_owned();
    let description = fm.get("description").map_or("", |s| s.trim()).to_owned();
    if !SLUG.is_match(&name) {
        return Err("name: lowercase words joined by dashes, e.g. weekly-linkedin-report".into());
    }
    if description.encode_utf16().count() < 20 {
        return Err("description: say what it does and when to use it (20+ characters)".into());
    }
    let body = c[2].trim();
    if body.encode_utf16().count() < 40 {
        return Err("Write the steps under the front matter".into());
    }
    Ok(Parsed {
        name,
        description: description.chars().take(600).collect(),
        body: body.to_owned(),
    })
}

/// The longest skill kept. A longer one is refused, never cut: half the steps would run as if they were all of them.
pub const MAX_CHARS: usize = 40_000;
const TOO_LONG: &str = "This skill is too long: 40,000 characters at most";

/// Where a skill's SKILL.md can be, for a link a person pastes: a GitHub page (repo, folder or file) or a skills.sh page
/// (`skills.sh/<owner>/<repo>/<skill>`, which lists GitHub repos). Every address is on raw.githubusercontent.com, so
/// a pasted link can't make the server open anything else.
pub fn addresses(link: &str) -> Vec<String> {
    let l = link.trim();
    let l = l.split(['?', '#']).next().unwrap_or("");
    let l = l
        .strip_prefix("https://")
        .or_else(|| l.strip_prefix("http://"))
        .unwrap_or(l);
    let l = l.strip_prefix("www.").unwrap_or(l);
    let parts: Vec<&str> = l.split('/').filter(|p| !p.is_empty()).collect();
    let plain = |p: &&str| {
        *p != ".."
            && *p != "."
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.%".contains(c))
    };
    if parts.len() < 3 || !parts[1..].iter().all(plain) {
        return vec![];
    }
    let at = |owner: &str, repo: &str, git_ref: &str, path: &str| {
        let repo = repo.strip_suffix(".git").unwrap_or(repo);
        format!("https://raw.githubusercontent.com/{owner}/{repo}/{git_ref}/{path}")
    };
    let file = |p: &[&str]| {
        let p = p.join("/");
        if p.to_lowercase().ends_with(".md") {
            p
        } else if p.is_empty() {
            "SKILL.md".to_owned()
        } else {
            format!("{p}/SKILL.md")
        }
    };
    let (owner, repo) = (parts[1], parts[2]);
    match (parts[0].to_lowercase().as_str(), &parts[3..]) {
        ("github.com", []) => vec![at(owner, repo, "HEAD", "SKILL.md")],
        ("github.com", ["blob" | "tree" | "raw", git_ref, path @ ..]) => {
            vec![at(owner, repo, git_ref, &file(path))]
        }
        ("raw.githubusercontent.com", [git_ref, path @ ..]) if !path.is_empty() => {
            vec![at(owner, repo, git_ref, &file(path))]
        }
        ("skills.sh", [skill]) => ["skills/", "", ".claude/skills/"]
            .iter()
            .map(|d| at(owner, repo, "HEAD", &format!("{d}{skill}/SKILL.md")))
            .chain([at(owner, repo, "HEAD", "SKILL.md")])
            .collect(),
        _ => vec![],
    }
}

/// A skill made ready to save from its text: a name as people write it ("Competitor Watch") becomes the saved form.
pub fn ready(md: &str) -> Result<Value, String> {
    if md.chars().count() > MAX_CHARS {
        return Err(TOO_LONG.into());
    }
    let md = md.replace("\r\n", "\n");
    let mut named = false;
    let md = md
        .trim()
        .split('\n')
        .map(|l| match l.strip_prefix("name:") {
            Some(n) if !named => {
                named = true;
                format!("name: {}", slug_of(n))
            }
            _ => l.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    let p = parse(&md)?;
    Ok(
        json!({ "slug": p.name, "title": title_of(&p.name), "description": p.description,
        "markdown": format!("---\nname: {}\ndescription: {}\n---\n\n{}", p.name, p.description, p.body) }),
    )
}

fn slug_of(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let s = s
        .split('-')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    s.chars()
        .take(49)
        .collect::<String>()
        .trim_matches('-')
        .to_owned()
}

/// The skills this company added (not ours): name, what it's for.
pub async fn team(db: &PgPool, company: &str) -> Result<Vec<Value>, sqlx::Error> {
    sqlx::query_scalar(
        "select jsonb_build_object('name', slug, 'title', title, 'for', description) from skills where company_id::text = $1 and archived_at is null order by slug",
    )
    .bind(company)
    .fetch_all(db)
    .await
}

/// Puts a team skill away with the agent it came with, or brings it back when the agent is (Undo).
pub async fn keep(db: &PgPool, company: &str, slug: &str, on: bool) -> Result<(), sqlx::Error> {
    sqlx::query("update skills set archived_at = case when $3 then null else now() end where company_id::text = $1 and slug = $2 and (archived_at is null) <> $3")
        .bind(company)
        .bind(slug)
        .bind(on)
        .execute(db)
        .await?;
    Ok(())
}

/// Brand casing for words a slug lowercases ("ai-prompts" → "AI prompts", "linkedin-post" → "LinkedIn post").
const CASED: &[(&str, &str)] = &[
    ("ai", "AI"),
    ("linkedin", "LinkedIn"),
    ("seo", "SEO"),
    ("aeo", "AEO"),
    ("geo", "GEO"),
    ("icp", "ICP"),
    ("abm", "ABM"),
    ("pr", "PR"),
    ("cta", "CTA"),
    ("b2b", "B2B"),
    ("url", "URL"),
    ("urls", "URLs"),
    ("faq", "FAQ"),
    ("faqs", "FAQs"),
    ("serp", "SERP"),
    ("gtm", "GTM"),
    ("crm", "CRM"),
    ("ppc", "PPC"),
    ("cro", "CRO"),
    ("ux", "UX"),
    ("api", "API"),
    ("youtube", "YouTube"),
    ("tiktok", "TikTok"),
];

/// A skill's title from its slug: words split on "-", brand words cased, the first word capitalised.
fn title_of(slug: &str) -> String {
    slug.split('-')
        .enumerate()
        .map(|(i, w)| match CASED.iter().find(|(k, _)| *k == w) {
            Some((_, v)) => (*v).to_owned(),
            None if i == 0 => {
                let mut c = w.chars();
                c.next()
                    .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default()
            }
            None => w.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Ours, by name (a broken file is skipped).
static BUILT_INS: LazyLock<BTreeMap<String, (String, String)>> = LazyLock::new(|| {
    Ours::iter()
        .filter(|f| f.ends_with("/SKILL.md"))
        .filter_map(|f| {
            let md = String::from_utf8(Ours::get(&f)?.data.into_owned()).ok()?;
            let p = parse(&md).ok()?;
            Some((p.name, (md, p.description)))
        })
        .collect()
});

fn ts(r: &sqlx::postgres::PgRow, k: &str) -> Value {
    r.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>(k)
        .ok()
        .flatten()
        .map_or(Value::Null, |d| {
            json!(d.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        })
}

pub async fn list(db: &PgPool, company: &str) -> Result<Value, sqlx::Error> {
    let team = sqlx::query(
        "select slug, title, description, version, updated_by, updated_at from skills where company_id::text = $1 and archived_at is null order by updated_at desc",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    let mut out: Vec<Value> = team
        .iter()
        .map(|r| {
            json!({ "slug": r.get::<String, _>("slug"), "title": r.get::<String, _>("title"), "description": r.get::<String, _>("description"),
                    "from": "team", "version": r.get::<i32, _>("version"), "updated_by": r.get::<Option<String>, _>("updated_by"), "updated_at": ts(r, "updated_at") })
        })
        .collect();
    let taken: Vec<String> = team.iter().map(|r| r.get("slug")).collect();
    for (name, (_, description)) in BUILT_INS.iter() {
        if !taken.contains(name) {
            out.push(json!({ "slug": name, "title": title_of(name), "description": description, "from": "gtm-engineers", "version": 1 }));
        }
    }
    Ok(Value::Array(out))
}

pub async fn get(db: &PgPool, company: &str, slug: &str) -> Result<Option<Value>, sqlx::Error> {
    let t = sqlx::query(
        "select s.slug, s.title, s.description, s.version, s.updated_by, s.updated_at, v.body from skills s
         join skill_versions v on v.skill_id = s.id and v.version = s.version
         where s.company_id::text = $1 and s.slug = $2 and s.archived_at is null",
    )
    .bind(company)
    .bind(slug)
    .fetch_optional(db)
    .await?;
    if let Some(r) = t {
        let (slug, description, body): (String, String, String) =
            (r.get("slug"), r.get("description"), r.get("body"));
        return Ok(Some(
            json!({ "slug": slug, "title": r.get::<String, _>("title"), "description": description, "from": "team",
            "version": r.get::<i32, _>("version"), "updated_by": r.get::<Option<String>, _>("updated_by"), "updated_at": ts(&r, "updated_at"),
            "markdown": format!("---\nname: {slug}\ndescription: {description}\n---\n\n{body}\n") }),
        ));
    }
    Ok(BUILT_INS.get(slug).map(|(md, description)| {
        json!({ "slug": slug, "title": title_of(slug), "description": description, "from": "gtm-engineers", "version": 1, "markdown": md })
    }))
}

pub enum SaveError {
    Bad(String),
    Db(sqlx::Error),
}

/// A team skill: new, or a new version of the company's own. Ours can be copied under a new name, not overwritten.
pub async fn save(db: &PgPool, company: &str, md: &str, who: &str) -> Result<Value, SaveError> {
    if md.chars().count() > MAX_CHARS {
        return Err(SaveError::Bad(TOO_LONG.into()));
    }
    let p = parse(md).map_err(SaveError::Bad)?;
    let mut tx = db.begin().await.map_err(SaveError::Db)?;
    let cur: Option<(uuid::Uuid,)> = sqlx::query_as(
        "select id from skills where company_id::text = $1 and slug = $2 for update",
    )
    .bind(company)
    .bind(&p.name)
    .fetch_optional(&mut *tx)
    .await
    .map_err(SaveError::Db)?;
    if cur.is_none() && BUILT_INS.contains_key(&p.name) {
        return Err(SaveError::Bad(format!(
            "{} is one of ours · give your version its own name",
            p.name
        )));
    }
    let (id, version): (uuid::Uuid, i32) = match cur {
        Some((id,)) => sqlx::query_as(
            "update skills set version = version + 1, description = $2, title = $3, updated_by = $4, updated_at = now(), archived_at = null where id = $1 returning id, version",
        )
        .bind(id)
        .bind(&p.description)
        .bind(title_of(&p.name))
        .bind(who),
        None => sqlx::query_as(
            "insert into skills (company_id, slug, title, description, updated_by) values ($1::uuid,$2,$3,$4,$5) returning id, version",
        )
        .bind(company)
        .bind(&p.name)
        .bind(title_of(&p.name))
        .bind(&p.description)
        .bind(who),
    }
    .fetch_one(&mut *tx)
    .await
    .map_err(SaveError::Db)?;
    sqlx::query(
        "insert into skill_versions (skill_id, version, body, saved_by) values ($1,$2,$3,$4)",
    )
    .bind(id)
    .bind(version)
    .bind(&p.body)
    .bind(who)
    .execute(&mut *tx)
    .await
    .map_err(SaveError::Db)?;
    tx.commit().await.map_err(SaveError::Db)?;
    Ok(json!({ "slug": p.name, "version": version }))
}

fn db_err(e: sqlx::Error) -> String {
    crate::engine_err(e.into())
}

pub async fn run(name: &str, a: &Value, ctx: &Ctx<'_>) -> Option<Result<Value, String>> {
    Some(match name {
        "skills_list" => list(ctx.db, &ctx.workspace_id).await.map_err(db_err),
        "skill_get" => match a.get("slug").and_then(Value::as_str) {
            Some(slug) => match get(ctx.db, &ctx.workspace_id, slug).await {
                Ok(Some(v)) => Ok(v),
                Ok(None) => Err(format!("No skill called {slug}")),
                Err(e) => Err(db_err(e)),
            },
            None => Err("Missing or bad input: slug".into()),
        },
        "skill_save" => save_tool(a, ctx).await,
        _ => return None,
    })
}

/// Team skills steer every teammate's AI: only an owner or admin's AI may save one (an API key is made by an admin).
async fn save_tool(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let md = a
        .get("markdown")
        .and_then(Value::as_str)
        .ok_or("Missing or bad input: markdown")?;
    let who = ctx.who.clone().unwrap_or_else(|| "AI".into());
    let email = who
        .split(['(', ')', ' ', '\t', '\n'])
        .next()
        .filter(|e| e.contains('@'))
        .map(str::to_lowercase);
    if let Some(email) = email {
        let role: Option<String> = sqlx::query_scalar(
            "select role from members where workspace_id::text = $1 and lower(email) = $2",
        )
        .bind(&ctx.workspace_id)
        .bind(&email)
        .fetch_optional(ctx.db)
        .await
        .map_err(db_err)?;
        if role.as_deref().is_none_or(|r| r == "member") {
            return Err(
                "Only an admin can save team skills · ask an admin, or keep the steps in this chat"
                    .into(),
            );
        }
    }
    save(ctx.db, &ctx.workspace_id, md, &who)
        .await
        .map_err(|e| match e {
            SaveError::Bad(m) => m,
            SaveError::Db(e) => db_err(e),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pasted_link_opens_only_github_text() {
        let raw = "https://raw.githubusercontent.com/acme/skills/";
        assert_eq!(
            addresses("https://github.com/acme/skills/blob/main/watch/SKILL.md?plain=1"),
            [format!("{raw}main/watch/SKILL.md")]
        );
        assert_eq!(
            addresses("github.com/acme/skills/tree/main/watch"),
            [format!("{raw}main/watch/SKILL.md")]
        );
        assert_eq!(
            addresses("https://github.com/acme/skills"),
            [format!("{raw}HEAD/SKILL.md")]
        );
        assert_eq!(
            addresses("https://skills.sh/acme/skills/watch")[0],
            format!("{raw}HEAD/skills/watch/SKILL.md")
        );
        for l in [
            "http://127.0.0.1/a/b/SKILL.md",
            "https://evil.com/github.com/a/b",
            "https://github.com@evil.com/a/b",
            "https://github.com/a/b/blob/main/../../../x/SKILL.md",
            "https://github.com/a",
            "",
        ] {
            assert!(addresses(l).is_empty(), "{l}");
        }
    }

    #[test]
    fn a_skill_from_outside_is_made_ready() {
        let md = "---\nname: Competitor Watch\ndescription: >\n  Checks competitors every week\n  and says what changed.\nlicense: MIT\n---\n\n1. Read each competitor's pricing page.\n2. Say what changed since last week.";
        let v = ready(md).expect("ready");
        assert_eq!(v["slug"], "competitor-watch");
        assert_eq!(
            v["description"],
            "Checks competitors every week and says what changed."
        );
        let again = parse(v["markdown"].as_str().unwrap_or_default()).expect("saves as it is");
        assert!(again.body.starts_with("1. Read each"));
        assert!(
            ready(&"x".repeat(MAX_CHARS + 1))
                .expect_err("refused")
                .contains("too long")
        );
    }
}
