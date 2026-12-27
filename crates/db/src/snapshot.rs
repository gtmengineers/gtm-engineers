//! A text snapshot of a database's schema from the system catalogs (no pg_dump in the bundled Postgres), sorted so
//! two databases migrated by different apps can be diffed line by line.

use sqlx::PgPool;

const PARTS: &[(&str, &str)] = &[
    (
        "ext",
        "select extname || ' ' || extversion from pg_extension",
    ),
    (
        "schema",
        "select nspname from pg_namespace where nspname not like 'pg_%' and nspname <> 'information_schema'",
    ),
    (
        "column",
        "select table_schema||'.'||table_name||'.'||column_name||' '||data_type||coalesce('('||character_maximum_length||')','')||' null='||is_nullable||' default='||coalesce(column_default,'') from information_schema.columns where table_schema not in ('pg_catalog','information_schema')",
    ),
    (
        "constraint",
        "select n.nspname||'.'||cl.relname||' '||c.conname||' '||pg_get_constraintdef(c.oid) from pg_constraint c join pg_class cl on cl.oid=c.conrelid join pg_namespace n on n.oid=cl.relnamespace where n.nspname not in ('pg_catalog','information_schema')",
    ),
    (
        "index",
        "select schemaname||' '||indexdef from pg_indexes where schemaname not in ('pg_catalog','information_schema')",
    ),
    (
        "function",
        "select n.nspname||'.'||p.proname||'('||pg_get_function_identity_arguments(p.oid)||') '||md5(pg_get_functiondef(p.oid)) from pg_proc p join pg_namespace n on n.oid=p.pronamespace where n.nspname not in ('pg_catalog','information_schema') and p.prokind in ('f','p')",
    ),
    (
        "trigger",
        "select tgrelid::regclass::text||' '||pg_get_triggerdef(oid) from pg_trigger where not tgisinternal",
    ),
    (
        "view",
        "select schemaname||'.'||viewname||' '||md5(definition) from pg_views where schemaname not in ('pg_catalog','information_schema')",
    ),
    (
        "sequence",
        "select schemaname||'.'||sequencename||' '||data_type::text from pg_sequences",
    ),
    (
        "type",
        "select n.nspname||'.'||t.typname||' '||coalesce((select string_agg(e.enumlabel, ',' order by e.enumsortorder) from pg_enum e where e.enumtypid=t.oid),'') from pg_type t join pg_namespace n on n.oid=t.typnamespace where n.nspname not in ('pg_catalog','information_schema','pg_toast') and t.typtype in ('e','d')",
    ),
];

pub async fn snapshot(pool: &PgPool) -> Result<String, sqlx::Error> {
    let mut lines = Vec::new();
    for (kind, sql) in PARTS {
        let rows: Vec<Option<String>> = sqlx::query_scalar(sql).fetch_all(pool).await?;
        lines.extend(rows.into_iter().flatten().map(|r| format!("{kind} {r}")));
    }
    lines.sort();
    Ok(lines.join("\n") + "\n")
}
