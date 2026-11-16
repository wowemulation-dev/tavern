// SPDX-License-Identifier: AGPL-3.0-only

//! v2 auth token repository.
//!
//! A v2 auth token bridges a pending v2 BGS logon (minted when the game
//! client sends `LogonRequestV2`) to the account that completed the
//! out-of-band web login. The account server binds the token to an
//! account when the web login completes; the BGS server consumes the
//! token at `VerifyAuthToken`.
//!
//! Uses the raw query API (not the `sqlx::query!` macro) so the crate
//! builds without a live `DATABASE_URL`; the query cache is regenerated
//! by `cargo sqlx prepare` when a database is available.

use chrono::{DateTime, Utc};
use sqlx::Executor;

use crate::DbError;

#[derive(sqlx::FromRow)]
struct TokenRow {
    token: String,
    account_id: i64,
    expires_at: DateTime<Utc>,
    used: bool,
}

/// Bind a pending v2 auth token to the account that completed the web
/// login. Overwrites any existing binding for the token.
pub async fn bind<'e, E>(executor: E, token: &str, account_id: i64) -> Result<(), DbError>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    let expires_at = Utc::now() + chrono::Duration::minutes(5);
    sqlx::query(
        r#"
        INSERT INTO v2_auth_tokens (token, account_id, expires_at)
        VALUES ($1, $2, $3)
        ON CONFLICT (token)
        DO UPDATE SET account_id = $2, expires_at = $3, used = FALSE
        "#,
    )
    .bind(token)
    .bind(account_id)
    .bind(expires_at)
    .execute(executor)
    .await?;
    Ok(())
}

/// Atomically consume an unused, unexpired token. Returns the account id
/// on success, or `None` if the token is missing, used, or expired.
pub async fn consume<'e, E>(executor: E, token: &str) -> Result<Option<i64>, DbError>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    let row = sqlx::query_as(
        r#"
        UPDATE v2_auth_tokens SET used = TRUE
        WHERE token = $1 AND used = FALSE AND expires_at > NOW()
        RETURNING token, account_id, expires_at, used
        "#,
    )
    .bind(token)
    .fetch_optional(executor)
    .await?;
    Ok(row.map(|r: TokenRow| r.account_id))
}
