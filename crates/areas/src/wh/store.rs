//! The warehouse's writes and reads (Node `pipeline/wh/store.ts`). Writes come from syncs (the app's own account).
//! Reads for agents and Ask AI go through [`wall`], which switches to the `wh_reader` role and sets the company, so
//! the database itself refuses rows from any other company (row-level security), whatever the query says.

use serde_json::{Map, Value};
use sha1::{Digest, Sha1};
use sqlx::{Executor, PgPool, Postgres, Transaction};

/// One number for one day (`dims` empty = the site / account total).
#[derive(Debug, Clone, PartialEq)]
pub struct Metric {
    pub day: String,
    pub metric: String,
    pub dims: Map<String, Value>,
    pub value: f64,
}
impl Metric {
    pub fn new(day: &str, metric: &str, dims: &Map<String, Value>, value: f64) -> Self {
        Metric {
            day: day.into(),
            metric: metric.into(),
            dims: dims.clone(),
            value,
        }
    }
}

/// Another account is signed in for this source now (another site, property or CRM): what was read from the last one
/// goes, and its history loads again. Only our copy: the account itself is never touched.
pub async fn start_over(db: &PgPool, company: &str, source: &str) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    for table in ["metrics_daily", "events", "deals", "identity", "raw"] {
        sqlx::query(&format!(
            "delete from wh.{table} where company_id = $1::uuid and source = $2"
        ))
        .bind(company)
        .bind(source)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "update wh.sources set cursor = '{}'::jsonb where company_id = $1::uuid and source = $2",
    )
    .bind(company)
    .bind(source)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    println!("[warehouse] {source} {company}: another account, starting its history again");
    Ok(())
}

/// Which sign-in a tool is on now: it changes when someone connects it again, with the same account or another.
pub async fn sign_in_of(db: &PgPool, company: &str, tool: &str) -> Option<String> {
    sqlx::query_scalar(
        "select account_id from connections where company_id::text = $1 and tool_key = $2",
    )
    .bind(company)
    .bind(tool)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .flatten()
}

/// Dimensions from pairs.
pub fn dims(pairs: &[(&str, &str)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), Value::String((*v).to_owned())))
        .collect()
}

/// Something that happened, once.
#[derive(Debug, Clone, Default)]
pub struct WhEvent {
    pub at: String,
    pub kind: String,
    pub external_id: String,
    pub account_id: Option<String>,
    pub person_id: Option<String>,
    pub content_id: Option<String>,
    pub deal_id: Option<String>,
    pub props: Map<String, Value>,
}

/// `JSON.stringify`: keys in their stored order, numbers as JavaScript writes them.
pub fn stringify(v: &Value) -> String {
    let mut out = String::new();
    write(v, &mut out);
    out
}
fn write(v: &Value, out: &mut String) {
    match v {
        Value::Number(n) => {
            let f = n.as_f64().unwrap_or(f64::NAN);
            if f.is_finite() {
                out.push_str(&crate::toolkit::js::num_str(f));
            } else {
                out.push_str("null");
            }
        }
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(x, out);
            }
            out.push(']');
        }
        Value::Object(m) => {
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(k.clone()).to_string());
                out.push(':');
                write(x, out);
            }
            out.push('}');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// The dimensions as stored: keys sorted, empty values left out.
pub fn stable(dims: &Map<String, Value>) -> String {
    let mut keys: Vec<&String> = dims.keys().collect();
    keys.sort();
    let mut m = Map::new();
    for k in keys {
        let v = &dims[k];
        if !v.is_null() && v.as_str() != Some("") {
            m.insert(k.clone(), v.clone());
        }
    }
    stringify(&Value::Object(m))
}
fn sha1_hex(s: &str) -> String {
    hex::encode(Sha1::digest(s.as_bytes()))
}
/// The row key of a set of dimensions ("" for none).
pub fn dims_key(dims: &Map<String, Value>) -> String {
    let s = stable(dims);
    if s == "{}" {
        String::new()
    } else {
        sha1_hex(&s)[..20].to_owned()
    }
}
/// The fingerprint of a raw object (unchanged ones are skipped).
pub fn hash_of(d: &Value) -> String {
    sha1_hex(&stringify(d))
}

/// A transaction behind the company wall: everything in it sees only `company`'s warehouse rows.
pub async fn wall<'a>(
    db: &'a PgPool,
    company: &str,
) -> Result<Transaction<'a, Postgres>, sqlx::Error> {
    let mut tx = db.begin().await?;
    tx.execute("set local role wh_reader").await?;
    sqlx::query("select set_config('app.company_id', $1, true)")
        .bind(company)
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

/// Upsert daily numbers in batches of 500. One row per (day, metric, dims): a later duplicate wins (Postgres refuses
/// an upsert that hits the same row twice in one statement). Returns rows written.
pub async fn put_metrics(
    db: &PgPool,
    company: &str,
    source: &str,
    input: &[Metric],
) -> Result<i64, sqlx::Error> {
    let mut order: Vec<String> = vec![];
    let mut seen: std::collections::HashMap<String, (&Metric, String, String)> = Default::default();
    for r in input {
        let k = dims_key(&r.dims);
        let id = format!("{}|{}|{k}", r.day, r.metric);
        if !seen.contains_key(&id) {
            order.push(id.clone());
        }
        seen.insert(id, (r, stable(&r.dims), k));
    }
    if order.len() < input.len() {
        eprintln!(
            "[wh] {source}: {} duplicate rows dropped before saving",
            input.len() - order.len()
        );
    }
    let rows: Vec<&(&Metric, String, String)> = order.iter().map(|k| &seen[k]).collect();
    let mut n = 0;
    for part in rows.chunks(500) {
        sqlx::query(
            "insert into wh.metrics_daily (company_id, day, source, metric, dims, dims_key, value)
             select $1::uuid, d, $2, m, j, k, v::numeric
               from unnest($3::date[], $4::text[], $5::jsonb[], $6::text[], $7::float8[]) as x(d, m, j, k, v)
             on conflict (company_id, day, source, metric, dims_key) do update set value = excluded.value, dims = excluded.dims",
        )
        .bind(company)
        .bind(source)
        .bind(
            part.iter()
                .map(|(r, _, _)| super::day(&r.day))
                .collect::<Vec<_>>(),
        )
        .bind(part.iter().map(|(r, _, _)| r.metric.clone()).collect::<Vec<_>>())
        .bind(
            part.iter()
                .map(|(_, s, _)| serde_json::from_str::<Value>(s).unwrap_or_default())
                .collect::<Vec<_>>(),
        )
        .bind(part.iter().map(|(_, _, k)| k.clone()).collect::<Vec<_>>())
        .bind(part.iter().map(|(r, _, _)| r.value).collect::<Vec<_>>())
        .execute(db)
        .await?;
        n += part.len() as i64;
    }
    Ok(n)
}

/// Upsert raw objects; returns how many were new or changed (unchanged ones are skipped by hash).
pub async fn put_raw(
    db: &PgPool,
    company: &str,
    source: &str,
    object: &str,
    items: &[(String, Value)],
) -> Result<i64, sqlx::Error> {
    let mut n = 0;
    for (id, data) in items {
        let r = sqlx::query(
            "insert into wh.raw (company_id, source, object, external_id, data, hash) values ($1::uuid, $2, $3, $4, $5::jsonb, $6)
             on conflict (company_id, source, object, external_id) do update set data = excluded.data, hash = excluded.hash, synced_at = now()
             where wh.raw.hash <> excluded.hash",
        )
        .bind(company)
        .bind(source)
        .bind(object)
        .bind(id)
        .bind(data)
        .bind(hash_of(data))
        .execute(db)
        .await?;
        n += r.rows_affected() as i64;
    }
    Ok(n)
}

pub async fn put_events(
    db: &PgPool,
    company: &str,
    source: &str,
    rows: &[WhEvent],
) -> Result<i64, sqlx::Error> {
    let mut n = 0;
    for e in rows {
        let r = sqlx::query(
            "insert into wh.events (company_id, at, kind, source, external_id, account_id, person_id, content_id, deal_id, props)
             values ($1::uuid, $2::timestamptz, $3, $4, $5, $6::uuid, $7::uuid, $8::uuid, $9::uuid, $10::jsonb) on conflict do nothing",
        )
        .bind(company)
        .bind(&e.at)
        .bind(&e.kind)
        .bind(source)
        .bind(&e.external_id)
        .bind(&e.account_id)
        .bind(&e.person_id)
        .bind(&e.content_id)
        .bind(&e.deal_id)
        .bind(Value::Object(e.props.clone()))
        .execute(db)
        .await?;
        n += r.rows_affected() as i64;
    }
    Ok(n)
}

/// Monthly partitions exist for the months a sync is about to write (history included).
pub async fn ensure_partitions(db: &PgPool, back: i32, ahead: i32) -> Result<i32, sqlx::Error> {
    Ok(
        sqlx::query_scalar::<_, Option<i32>>("select wh.ensure_partitions($1, $2)")
            .bind(back)
            .bind(ahead)
            .fetch_one(db)
            .await?
            .unwrap_or(0),
    )
}

/// Database size in bytes, and the warehouse's share.
pub async fn db_size(db: &PgPool) -> Result<(f64, f64), sqlx::Error> {
    sqlx::query_as(
        "select pg_database_size(current_database())::float8,
           coalesce((select sum(pg_total_relation_size(c.oid)) from pg_class c join pg_namespace n on n.oid = c.relnamespace
                      where n.nspname = 'wh' and c.relkind in ('r','p','m')), 0)::float8",
    )
    .fetch_one(db)
    .await
}

/// Search Console page × query detail older than 90 days becomes weekly totals (source `search_console_week`, day =
/// the week's Monday); site and page totals stay daily. Position is impression-weighted.
pub async fn rollup(db: &PgPool) -> Result<i32, sqlx::Error> {
    Ok(sqlx::query_scalar::<_, Option<i32>>(
        "with old as (
            delete from wh.metrics_daily where source = 'search_console' and day < date_trunc('week', current_date - 90)::date and dims ? 'query' returning *
          ), agg as (
            select company_id, date_trunc('week', day)::date as wk, dims, dims_key,
                   sum(value) filter (where metric = 'clicks') as clicks, sum(value) filter (where metric = 'impressions') as impr
            from old where metric in ('clicks', 'impressions') group by 1, 2, 3, 4
          ), pos as (
            select o.company_id, date_trunc('week', o.day)::date as wk, o.dims_key,
                   sum(o.value * coalesce(i.value, 0)) / nullif(sum(coalesce(i.value, 0)), 0) as position
            from old o left join old i on i.company_id = o.company_id and i.day = o.day and i.dims_key = o.dims_key and i.metric = 'impressions'
            where o.metric = 'position' group by 1, 2, 3
          ), ins as (
            insert into wh.metrics_daily (company_id, day, source, metric, dims, dims_key, value)
            select company_id, wk, 'search_console_week', m.metric, dims, dims_key, m.v from agg
              cross join lateral (values ('clicks', clicks), ('impressions', impr)) m(metric, v) where m.v is not null
            union all
            select p.company_id, p.wk, 'search_console_week', 'position', a.dims, p.dims_key, round(p.position, 2) from pos p join agg a using (company_id, wk, dims_key) where p.position is not null
            on conflict (company_id, day, source, metric, dims_key) do update set value = excluded.value
            returning 1
          ) select count(*)::int from ins",
    )
    .fetch_one(db)
    .await?
    .unwrap_or(0))
}
