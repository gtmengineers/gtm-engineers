//! GET /api/v/frame.session (the app's `pipeline/views/frame-session.ts`): who's signed in, the company they work in,
//! their role and the company switcher.
use super::{CompanySession, R, iso, page};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

pub async fn view(db: &PgPool, s: &CompanySession) -> R<Value> {
    let c = sqlx::query("select id::text as id, name, coalesce(domain, '') as domain, created_at from workspaces where id = $1::uuid")
        .bind(&s.company_id)
        .fetch_optional(db)
        .await?;
    let list = if s.user.id == "demo" {
        vec![]
    } else {
        // One added and left before set-up isn't listed, unless it's the one open now ("Add a company" opens it again).
        gtm_auth::own::listed_companies(db, &s.user.id, &s.company_id).await?
    };
    let mut groups: Vec<Value> = vec![];
    for (gid, gname, cid, cname, role) in list {
        let id = gid.unwrap_or_else(|| format!("company:{cid}"));
        let company =
            json!({ "id": cid, "name": cname, "role": role, "current": cid == s.company_id });
        match groups.iter_mut().find(|g| g["id"] == json!(id)) {
            Some(g) => g["companies"].as_array_mut().expect("array").push(company),
            None => groups
                .push(json!({ "id": id, "name": gname.unwrap_or(cname), "companies": [company] })),
        }
    }
    let (cid, cname, domain, created) = match &c {
        Some(r) => (
            r.get::<String, _>("id"),
            r.get::<String, _>("name"),
            r.get::<String, _>("domain"),
            iso(r.get("created_at")),
        ),
        None => (
            s.company_id.clone(),
            String::new(),
            String::new(),
            super::EPOCH.into(),
        ),
    };
    if groups.is_empty() && c.is_some() {
        groups.push(json!({ "id": format!("company:{cid}"), "name": cname, "companies": [{ "id": cid, "name": cname, "role": s.role.as_str(), "current": true }] }));
    }
    let name = s.user.name.trim().to_owned();
    let first = name.split_whitespace().next().unwrap_or("").to_owned();
    // Their language (Settings › Account), or null for the Mac's / browser's.
    let lang: Option<String> = if s.user.id == "demo" {
        None
    } else {
        sqlx::query_scalar("select lang from users where id::text = $1")
            .bind(&s.user.id)
            .fetch_optional(db)
            .await
            .ok()
            .flatten()
            .flatten()
    };
    let user = json!({ "id": s.user.id, "email": s.user.email, "name": s.user.name, "lang": lang });
    let version = super::hash_of(
        &json!({ "u": user, "c": s.company_id, "r": s.role.as_str(), "groups": groups }),
    );
    Ok(page(
        i64::from(version),
        json!({
            "me": { "id": s.user.id, "name": name, "first": first, "email": s.user.email, "role": cap(s.role.as_str()), "lang": lang },
            "company": { "id": cid, "name": cname, "site": domain, "pitch": "", "market": "" },
            "role": s.role.as_str(), "groups": groups,
        }),
        vec![],
        &created,
    ))
}
