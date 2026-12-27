//! "Your pictures": a company's own pictures for its landing pages (the app's `pipeline/abm-lp/pictures.ts`).
//! Uploaded once, picked on any page, in any picture field. Stored like the link-preview upload (lp-share/<co>/up-…,
//! public through /api/lp/share), so a page keeps a short path the app serves. Approved creatives from the Creatives
//! agent show too; picking one copies it here once.

use super::{Lp, LpError, R};
use crate::toolkit::js;
use serde_json::{Value, json};
use sqlx::Row;

/// The short path a page keeps for a stored picture.
pub fn pic_path(key: &str) -> String {
    format!(
        "/api/lp/share/{}",
        key.strip_prefix("lp-share/").unwrap_or(key)
    )
}

/// A file or creative name made safe to show: no extension, letters, digits and a few marks, 80 characters.
pub fn name_of(s: &str) -> String {
    let s = match s.rfind('.') {
        Some(i)
            if (2..=4).contains(&(s.len() - i - 1))
                && s[i + 1..].bytes().all(|b| b.is_ascii_alphanumeric()) =>
        {
            &s[..i]
        }
        _ => s,
    };
    let mut out = String::new();
    let mut gap = false;
    for c in s.chars() {
        if c.is_alphanumeric() || matches!(c, ' ' | '_' | '.' | '-') {
            out.push(c);
            gap = false;
        } else if !gap {
            out.push(' ');
            gap = true;
        }
    }
    js::slice(out.trim(), 80)
}

fn iso(col: &str) -> String {
    format!("to_char({col} at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"')")
}

fn picture(id: &str, key: &str, name: &str, source: &str, at: &str) -> Value {
    json!({ "id": id, "path": pic_path(key), "name": name, "source": source, "at": at })
}

fn creative_name(tags: &Value, size: &str) -> String {
    let pick = |k: &str| {
        tags[k]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    name_of(
        &pick("hook")
            .or_else(|| pick("angle"))
            .unwrap_or_else(|| format!("Ad · {size}")),
    )
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// Yours, newest first, and approved creatives not copied yet.
pub async fn list_pictures(lp: &Lp, company: &str) -> R<Value> {
    let rows = sqlx::query(&format!(
        "select id::text, key, name, source, creative_id::text, {} as at from lp_pictures where company_id = $1 order by created_at desc limit 300",
        iso("created_at")
    ))
    .bind(company)
    .fetch_all(&lp.db)
    .await?;
    let copied: Vec<String> = rows
        .iter()
        .filter_map(|r| r.get::<Option<String>, _>("creative_id"))
        .collect();
    let cs = if is_uuid(company) {
        sqlx::query(
            "select id::text, asset_key, size, tags from creatives where company_id = $1::uuid and status = 'approved' and kind = 'image' and asset_key is not null order by created_at desc limit 60",
        )
        .bind(company)
        .fetch_all(&lp.db)
        .await
        .unwrap_or_default()
    } else {
        vec![]
    };
    let creatives: Vec<Value> = cs
        .iter()
        .filter(|c| !copied.contains(&c.get::<String, _>("id")))
        .map(|c| {
            let tags: Option<Value> = c.try_get("tags").ok().flatten();
            let size: Option<String> = c.try_get("size").ok().flatten();
            let key: String = c.get("asset_key");
            json!({ "id": c.get::<String, _>("id"), "name": creative_name(&tags.unwrap_or(Value::Null), size.as_deref().unwrap_or("")), "view": lp.files.signed_url(&key).unwrap_or_else(|| format!("/api/ads/file?k={}", crate::abm_linkedin::util::encode_uri_component(&key))) })
        })
        .collect();
    let pictures: Vec<Value> = rows
        .iter()
        .map(|r| {
            picture(
                &r.get::<String, _>("id"),
                &r.get::<String, _>("key"),
                &r.get::<String, _>("name"),
                &r.get::<String, _>("source"),
                &r.get::<String, _>("at"),
            )
        })
        .collect();
    Ok(json!({ "pictures": pictures, "creatives": creatives }))
}

/// Keep an uploaded picture (PNG, JPG or WebP; anything else is a 415).
pub async fn add_picture(
    lp: &Lp,
    company: &str,
    user: Option<&str>,
    bytes: &[u8],
    name: &str,
) -> R<Value> {
    let key = super::share::upload_share(lp, company, bytes).await?;
    let name = name_of(name);
    let r = sqlx::query(&format!(
        "insert into lp_pictures (company_id, key, name, source, created_by) values ($1, $2, $3, 'upload', $4) returning id::text, {} as at",
        iso("created_at")
    ))
    .bind(company)
    .bind(&key)
    .bind(&name)
    .bind(user)
    .fetch_one(&lp.db)
    .await?;
    Ok(picture(
        &r.get::<String, _>("id"),
        &key,
        &name,
        "upload",
        &r.get::<String, _>("at"),
    ))
}

/// An approved creative becomes one of your pictures (copied once; picking it again returns the same one).
pub async fn from_creative(lp: &Lp, company: &str, user: Option<&str>, creative: &str) -> R<Value> {
    let have = sqlx::query(&format!(
        "select id::text, key, name, {} as at from lp_pictures where company_id = $1 and creative_id = $2::uuid",
        iso("created_at")
    ))
    .bind(company)
    .bind(creative)
    .fetch_optional(&lp.db)
    .await?;
    if let Some(h) = have {
        return Ok(picture(
            &h.get::<String, _>("id"),
            &h.get::<String, _>("key"),
            &h.get::<String, _>("name"),
            "creative",
            &h.get::<String, _>("at"),
        ));
    }
    let c = sqlx::query(
        "select asset_key, size, tags from creatives where company_id = $1::uuid and id = $2::uuid and status = 'approved' and asset_key is not null",
    )
    .bind(company)
    .bind(creative)
    .fetch_optional(&lp.db)
    .await?
    .ok_or_else(|| LpError::new(415, "That creative isn't approved, or it's gone"))?;
    let asset: String = c.get("asset_key");
    let bytes = lp
        .files
        .read(&asset)
        .await
        .ok_or_else(|| LpError::new(415, "Couldn't read that creative. Try again."))?;
    let key = super::share::upload_share(lp, company, &bytes).await?;
    let tags: Option<Value> = c.try_get("tags").ok().flatten();
    let size: Option<String> = c.try_get("size").ok().flatten();
    let name = creative_name(&tags.unwrap_or(Value::Null), size.as_deref().unwrap_or(""));
    let r = sqlx::query(&format!(
        "insert into lp_pictures (company_id, key, name, source, creative_id, created_by) values ($1, $2, $3, 'creative', $4::uuid, $5) returning id::text, {} as at",
        iso("created_at")
    ))
    .bind(company)
    .bind(&key)
    .bind(&name)
    .bind(creative)
    .bind(user)
    .fetch_one(&lp.db)
    .await?;
    Ok(picture(
        &r.get::<String, _>("id"),
        &key,
        &name,
        "creative",
        &r.get::<String, _>("at"),
    ))
}

/// Removes a picture no page uses → Ok(None); one in use → Ok(Some(how many pages and versions use it)).
pub async fn remove_picture(lp: &Lp, company: &str, id: &str) -> R<Option<i64>> {
    let key: Option<String> =
        sqlx::query_scalar("select key from lp_pictures where company_id = $1 and id = $2::uuid")
            .bind(company)
            .bind(id)
            .fetch_optional(&lp.db)
            .await?;
    let Some(key) = key else { return Ok(None) };
    let path = pic_path(&key);
    let mut like = String::from("%");
    for c in path.chars() {
        if matches!(c, '%' | '_' | '\\') {
            like.push('\\');
        }
        like.push(c);
    }
    like.push('%');
    let n: i64 = sqlx::query_scalar(
        "select ((select count(*) from abm_lp_pages where company_id = $1 and doc::text like $2)::int
          + (select count(*) from abm_lp_versions where company_id = $1 and doc::text like $2)::int)::bigint",
    )
    .bind(company)
    .bind(&like)
    .fetch_one(&lp.db)
    .await?;
    if n > 0 {
        return Ok(Some(n));
    }
    sqlx::query("delete from lp_pictures where company_id = $1 and id = $2::uuid")
        .bind(company)
        .bind(id)
        .execute(&lp.db)
        .await?;
    let _ = lp.files.delete(&key).await;
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_paths() {
        assert_eq!(name_of("Hero shot (final).PNG"), "Hero shot  final");
        assert_eq!(name_of("a.b.c"), "a.b.c");
        assert_eq!(
            pic_path("lp-share/co/up-1.png"),
            "/api/lp/share/co/up-1.png"
        );
    }
}
