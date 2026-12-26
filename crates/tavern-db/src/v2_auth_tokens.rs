// SPDX-License-Identifier: AGPL-3.0-only

//! v2 auth token repository.
//!
//! Two token kinds (PLAN.md A1), one table:
//!
//! - **challenge** — bridges a single pending v2 BGS logon. Minted by the
//!   BGS server at `LogonRequestV2` (session-bound, account-unassigned),
//!   bound to an account by the account server when the out-of-band web
//!   login completes, consumed single-use at `VerifyAuthToken`.
//! - **cached** — long-lived, revocable, account-bound token issued by
//!   `GenerateAuthToken` after a successful logon. The client stores it
//!   and presents it in `LogonOptions.auth_token` at the next logon; a
//!   valid cached token completes authentication without a challenge.
//!   Multi-use until expiry or revocation.
//!
//! Uses the raw query API (not the `sqlx::query!` macro) so the crate
//! builds without a live `DATABASE_URL`; the query cache is regenerated
//! by `cargo sqlx prepare` when a database is available.

use chrono::Utc;
use sqlx::Executor;

use crate::DbError;

/// Challenge-token lifetime. Refreshed when the web login binds the
/// token, so the window runs from the moment the client can act on it.
const CHALLENGE_TTL_MINUTES: i64 = 5;

/// Cached-token lifetime. Long-lived by design — it survives reconnects —
/// so revocation (`revoke`, `revoke_account`) is the safety valve rather
/// than a short TTL.
const CACHED_TTL_DAYS: i64 = 30;

#[derive(sqlx::FromRow)]
struct AccountRow {
    account_id: Option<i64>,
}

/// Mint an unassigned challenge token bound to the session that will
/// present it. `bind` fills in the account when the web login completes.
pub async fn mint_challenge<'e, E>(
    executor: E,
    token: &str,
    session_id: &str,
) -> Result<(), DbError>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    let expires_at = Utc::now() + chrono::Duration::minutes(CHALLENGE_TTL_MINUTES);
    sqlx::query(
        r#"
        INSERT INTO v2_auth_tokens (token, kind, session_id, expires_at)
        VALUES ($1, 'challenge', $2, $3)
        "#,
    )
    .bind(token)
    .bind(session_id)
    .bind(expires_at)
    .execute(executor)
    .await?;
    Ok(())
}

/// Mint a long-lived cached auth token for an authenticated account.
/// `session_id` records which session requested it (audit); validation
/// does not require the presenting session to match.
pub async fn mint_cached<'e, E>(
    executor: E,
    token: &str,
    account_id: i64,
    session_id: &str,
) -> Result<(), DbError>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    let expires_at = Utc::now() + chrono::Duration::days(CACHED_TTL_DAYS);
    sqlx::query(
        r#"
        INSERT INTO v2_auth_tokens (token, kind, account_id, session_id, expires_at)
        VALUES ($1, 'cached', $2, $3, $4)
        "#,
    )
    .bind(token)
    .bind(account_id)
    .bind(session_id)
    .bind(expires_at)
    .execute(executor)
    .await?;
    Ok(())
}

/// Bind a pending challenge token to the account that completed the web
/// login. Overwrites any existing binding and refreshes the expiry.
pub async fn bind<'e, E>(executor: E, token: &str, account_id: i64) -> Result<(), DbError>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    let expires_at = Utc::now() + chrono::Duration::minutes(CHALLENGE_TTL_MINUTES);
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

/// Atomically consume an unused, unexpired, account-bound challenge
/// token. Returns the account id on success, or `None` if the token is
/// missing, used, expired, unbound, or minted for a different session.
///
/// The session check implements the PLAN.md A1 rule that a token minted
/// for another session is rejected; tokens minted before the
/// session-binding column existed (or by an older server) carry
/// `session_id IS NULL` and stay consumable.
pub async fn consume<'e, E>(
    executor: E,
    token: &str,
    session_id: &str,
) -> Result<Option<i64>, DbError>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    let row = sqlx::query_as(
        r#"
        UPDATE v2_auth_tokens SET used = TRUE
        WHERE token = $1 AND used = FALSE AND expires_at > NOW()
          AND account_id IS NOT NULL
          AND (session_id IS NULL OR session_id = $2)
        RETURNING account_id
        "#,
    )
    .bind(token)
    .bind(session_id)
    .fetch_optional(executor)
    .await?;
    Ok(row.and_then(|r: AccountRow| r.account_id))
}

/// Validate a cached token presented in `LogonOptions.auth_token`:
/// account-bound, unrevoked, unexpired. Cached tokens are multi-use —
/// this does not consume them.
pub async fn validate_cached<'e, E>(executor: E, token: &str) -> Result<Option<i64>, DbError>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    let row = sqlx::query_as(
        r#"
        SELECT account_id FROM v2_auth_tokens
        WHERE token = $1 AND kind = 'cached' AND used = FALSE
          AND revoked_at IS NULL AND expires_at > NOW()
          AND account_id IS NOT NULL
        "#,
    )
    .bind(token)
    .fetch_optional(executor)
    .await?;
    Ok(row.and_then(|r: AccountRow| r.account_id))
}

/// Revoke a single cached token (the device holding it logs out).
/// Returns whether a row was revoked.
pub async fn revoke<'e, E>(executor: E, token: &str) -> Result<bool, DbError>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    let result = sqlx::query(
        r#"
        UPDATE v2_auth_tokens SET revoked_at = NOW()
        WHERE token = $1 AND revoked_at IS NULL
        "#,
    )
    .bind(token)
    .execute(executor)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Revoke every cached token for an account (password change, "log out
/// all devices"). Returns the number of tokens revoked.
pub async fn revoke_account<'e, E>(executor: E, account_id: i64) -> Result<u64, DbError>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    let result = sqlx::query(
        r#"
        UPDATE v2_auth_tokens SET revoked_at = NOW()
        WHERE account_id = $1 AND kind = 'cached' AND revoked_at IS NULL
        "#,
    )
    .bind(account_id)
    .execute(executor)
    .await?;
    Ok(result.rows_affected())
}
