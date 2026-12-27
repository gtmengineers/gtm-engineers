//! The warehouse records behind each agent's views (the app's `pipeline/b/records.ts`): read behind the company wall
//! (`wh_mart.records`, `wh_mart.area_versions`).
use serde_json::Value;
use sqlx::{Postgres, Row, Transaction};

#[derive(Debug, Clone)]
pub struct Rec {
    pub key: String,
    pub doc: Value,
    pub sort: i32,
}

/// Every record of an area, grouped by kind, in order (kind, sort, key).
pub async fn area_records(
    c: &mut Transaction<'_, Postgres>,
    area: &str,
) -> Result<Vec<(String, Vec<Rec>)>, sqlx::Error> {
    let rows = sqlx::query(
        "select kind, key, doc, sort from wh_mart.records where area = $1 order by kind, sort, key",
    )
    .bind(area)
    .fetch_all(&mut **c)
    .await?;
    let mut out: Vec<(String, Vec<Rec>)> = vec![];
    for r in rows {
        let kind: String = r.get("kind");
        let rec = Rec {
            key: r.get("key"),
            doc: r.get("doc"),
            sort: r.get("sort"),
        };
        match out.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, l)) => l.push(rec),
            None => out.push((kind, vec![rec])),
        }
    }
    Ok(out)
}

/// The area's version and when it last changed (0 and the epoch when it never did).
pub async fn area_version(
    c: &mut Transaction<'_, Postgres>,
    area: &str,
) -> Result<(i64, String), sqlx::Error> {
    let r = sqlx::query(
        "select version::text as version, updated_at from wh_mart.area_versions where area = $1",
    )
    .bind(area)
    .fetch_optional(&mut **c)
    .await?;
    Ok(match r {
        Some(r) => (
            r.get::<String, _>("version").parse().unwrap_or(0),
            super::iso(r.get("updated_at")),
        ),
        None => (0, super::EPOCH.into()),
    })
}

/// The records of one kind of an area (from `area_records`).
pub fn of<'a>(m: &'a [(String, Vec<Rec>)], kind: &str) -> &'a [Rec] {
    m.iter()
        .find(|(k, _)| k == kind)
        .map(|(_, v)| v.as_slice())
        .unwrap_or(&[])
}
/// The one record (key "=") of a kind: its `doc.value`.
pub fn one(m: &[(String, Vec<Rec>)], kind: &str) -> Option<Value> {
    of(m, kind)
        .iter()
        .find(|r| r.key == "=")
        .map(|r| r.doc["value"].clone())
}
/// Every listed record (key not "=") of a kind: their `doc.value`s.
pub fn list(m: &[(String, Vec<Rec>)], kind: &str) -> Vec<Value> {
    of(m, kind)
        .iter()
        .filter(|r| r.key != "=")
        .map(|r| r.doc["value"].clone())
        .collect()
}

// ---- writes (the app's putRecords, patchRecord, getRecord, recordsOf) ----------------------------------------------

/// Upsert records of one kind (one statement). `replace` also removes that kind's rows not in `recs`.
pub async fn put(
    db: &sqlx::PgPool,
    company: &str,
    area: &str,
    kind: &str,
    recs: &[Rec],
    replace: bool,
) -> Result<(), sqlx::Error> {
    // One transaction, checked against a chat tool call's guard (a stopped run writes nothing).
    let mut tx = db.begin().await?;
    super::runs::owned_in(&mut tx).await?;
    put_in(&mut tx, company, area, kind, recs, replace).await?;
    tx.commit().await?;
    Ok(())
}

/// `put` inside the caller's transaction (which has already called `runs::owned_in`).
pub async fn put_in(
    c: &mut sqlx::PgConnection,
    company: &str,
    area: &str,
    kind: &str,
    recs: &[Rec],
    replace: bool,
) -> Result<(), sqlx::Error> {
    if !recs.is_empty() {
        let rows: Vec<Value> = recs
            .iter()
            .map(|r| serde_json::json!({ "key": r.key, "doc": r.doc, "sort": r.sort }))
            .collect();
        sqlx::query(
            "insert into wh.records (company_id, area, kind, key, doc, sort)
               select $1::uuid, $2, $3, x.key, x.doc, x.sort from jsonb_to_recordset($4::jsonb) as x(key text, doc jsonb, sort int)
               on conflict (company_id, kind, key) do update set doc = excluded.doc, sort = excluded.sort, area = excluded.area, updated_at = now()",
        )
        .bind(company)
        .bind(area)
        .bind(kind)
        .bind(crate::wh::store::stringify(&Value::Array(rows)))
        .execute(&mut *c)
        .await?;
    }
    if replace {
        let keys: Vec<&str> = recs.iter().map(|r| r.key.as_str()).collect();
        sqlx::query("delete from wh.records where company_id = $1::uuid and kind = $2 and not (key = any($3::text[]))")
            .bind(company)
            .bind(kind)
            .bind(&keys)
            .execute(&mut *c)
            .await?;
    }
    Ok(())
}
/// One record (key "=") holding `{ value }`, replacing the kind.
pub async fn put_one(
    db: &sqlx::PgPool,
    company: &str,
    area: &str,
    kind: &str,
    value: Value,
) -> Result<(), sqlx::Error> {
    let r = Rec {
        key: "=".into(),
        doc: serde_json::json!({ "value": value }),
        sort: 0,
    };
    put(db, company, area, kind, &[r], true).await
}
/// A list saved as one record per item (its id, else its place), replacing the kind; an empty list removes it.
pub async fn put_list(
    db: &sqlx::PgPool,
    company: &str,
    area: &str,
    kind: &str,
    rows: &[Value],
) -> Result<(), sqlx::Error> {
    let recs: Vec<Rec> = rows
        .iter()
        .take(500)
        .enumerate()
        .map(|(i, x)| {
            let id = match x {
                Value::Object(m) => m.get("id").filter(|v| crate::toolkit::js::truthy(v)),
                Value::Array(_) => None,
                _ => None,
            };
            Rec {
                key: id.map_or_else(|| format!("#{i}"), crate::toolkit::js::string),
                doc: serde_json::json!({ "value": x }),
                sort: i as i32,
            }
        })
        .collect();
    put(db, company, area, kind, &recs, true).await?;
    if rows.is_empty() {
        let mut tx = db.begin().await?;
        super::runs::owned_in(&mut tx).await?;
        sqlx::query("delete from wh.records where company_id = $1::uuid and kind = $2")
            .bind(company)
            .bind(kind)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }
    Ok(())
}
pub async fn patch(
    db: &sqlx::PgPool,
    company: &str,
    kind: &str,
    key: &str,
    patch: &Value,
) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    super::runs::owned_in(&mut tx).await?;
    sqlx::query("update wh.records set doc = doc || $4::jsonb, updated_at = now() where company_id = $1::uuid and kind = $2 and key = $3")
        .bind(company)
        .bind(kind)
        .bind(key)
        .bind(crate::wh::store::stringify(patch))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
pub async fn get(
    db: &sqlx::PgPool,
    company: &str,
    kind: &str,
    key: &str,
) -> Result<Option<Value>, sqlx::Error> {
    sqlx::query_scalar(
        "select doc from wh.records where company_id = $1::uuid and kind = $2 and key = $3",
    )
    .bind(company)
    .bind(kind)
    .bind(key)
    .fetch_optional(db)
    .await
}
/// Every record of a kind, in order (sort, key).
pub async fn of_kind(
    db: &sqlx::PgPool,
    company: &str,
    kind: &str,
) -> Result<Vec<Rec>, sqlx::Error> {
    let rows = sqlx::query(
        "select key, doc, sort from wh.records where company_id = $1::uuid and kind = $2 order by sort, key",
    )
    .bind(company)
    .bind(kind)
    .fetch_all(db)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Rec {
            key: r.get("key"),
            doc: r.get("doc"),
            sort: r.get::<Option<i32>, _>("sort").unwrap_or(0),
        })
        .collect())
}
/// Remove one record.
pub async fn remove(
    db: &sqlx::PgPool,
    company: &str,
    kind: &str,
    key: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    super::runs::owned_in(&mut tx).await?;
    sqlx::query("delete from wh.records where company_id = $1::uuid and kind = $2 and key = $3")
        .bind(company)
        .bind(kind)
        .bind(key)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
