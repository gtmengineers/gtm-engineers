//! Warehouse sources on and off for the Connections screens: one doorway into the warehouse module (`crate::wh`,
//! Node `pipeline/wh/sync.ts` enableSource / disableSource and `wh/link.ts` syncWarehouse), so both use the same
//! rules and bookings.

use sqlx::PgPool;

fn db_err(e: crate::wh::sync::Error) -> sqlx::Error {
    match e {
        crate::wh::sync::Error::Db(e) => e,
        crate::wh::sync::Error::Say(m) => sqlx::Error::Protocol(m),
    }
}

/// Turn a source on (idempotent) and book its first run now.
pub async fn enable_source(
    db: &PgPool,
    company: &str,
    source: &str,
    connection: Option<&str>,
) -> Result<(), sqlx::Error> {
    crate::wh::sync::enable_source(db, crate::wh::BUILTIN, company, source, connection)
        .await
        .map_err(db_err)
}

/// Pause a source (its data stays).
pub async fn disable_source(db: &PgPool, company: &str, source: &str) -> Result<(), sqlx::Error> {
    crate::wh::sync::disable_source(db, company, source)
        .await
        .map_err(db_err)
}

/// Every source on or off from the company's connections.
pub async fn sync_warehouse(db: &PgPool, company: &str) -> Result<(), sqlx::Error> {
    crate::wh::link::sync_warehouse(db, company)
        .await
        .map_err(db_err)
}
