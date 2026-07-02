// SPDX-License-Identifier: AGPL-3.0-only

//! Database pool, migrations, and repositories for Tavern.
//!
//! Backed by PostgreSQL via `sqlx`. This crate owns the connection pool and
//! the embedded migration set (under `migrations/`). Compile-time-checked
//! query repositories live in [`accounts`] and [`credentials`]; more tables
//! arrive in a later milestone. Pool and migration helpers are in [`connect`]
//! and [`run_migrations`].

pub mod accounts;
pub mod authorization_codes;
pub mod credentials;
pub mod device_authorizations;
pub mod oauth_clients;
pub mod refresh_tokens;
pub mod service_tickets;
pub mod sessions;

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use thiserror::Error;

/// Re-export so callers depend on one crate without a separate `sqlx` import.
pub use sqlx;

/// Errors returned by `tavern-db`.
#[derive(Debug, Error)]
pub enum DbError {
    /// A connection or query failure from `sqlx`.
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),

    /// A migration failure from `sqlx::migrate`.
    #[error("migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
}

/// Build a Postgres connection pool for the given `database_url`.
///
/// The pool is the single shared connection source; inject it as application
/// state. Max connections is tuned for a small self-hosted server.
pub async fn connect(database_url: &str) -> Result<PgPool, DbError> {
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .connect(database_url)
        .await?;
    Ok(pool)
}

/// Apply all pending migrations from the embedded set.
///
/// Idempotent: `sqlx` records applied versions in `_sqlx_migrations`, so this
/// is safe to call on every startup. The binary layer decides whether to call
/// this (typically gated by an admin/auto-migrate flag).
pub async fn run_migrations(pool: &PgPool) -> Result<(), DbError> {
    sqlx::migrate!("./migrations").run(pool).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The integration tests require a live database. They are skipped when
    /// `DATABASE_URL` is unset so `cargo test` stays green without infra.
    fn db_url() -> Option<String> {
        std::env::var("DATABASE_URL")
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    }

    #[tokio::test]
    async fn migrations_apply_and_round_trip() {
        let Some(url) = db_url() else {
            eprintln!("skipping: DATABASE_URL not set");
            return;
        };

        let pool = connect(&url).await.expect("connect");
        run_migrations(&pool).await.expect("migrate");

        // Use a transaction and roll back so repeated runs leave no rows.
        let mut tx = pool.begin().await.expect("begin tx");

        let (id,): (i64,) = sqlx::query_as("INSERT INTO accounts (email) VALUES ($1) RETURNING id")
            .bind("round-trip@example.com")
            .fetch_one(&mut *tx)
            .await
            .expect("insert account");

        assert!(id > 0);

        let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM accounts WHERE id = $1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .expect("count");
        assert_eq!(count, 1);

        tx.rollback().await.expect("rollback");
    }
}
