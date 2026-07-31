// SPDX-License-Identifier: AGPL-3.0-only

//! BGS session token repository for session restore.

use chrono::{DateTime, Utc};
use sqlx::Executor;

use crate::DbError;

#[derive(sqlx::FromRow)]
pub struct BgsSessionRow {
    pub sso_id: Vec<u8>,
    pub account_id: i64,
    pub battle_tag: String,
    pub build: Option<i32>,
    pub platform: Option<String>,
    pub locale: Option<String>,
    pub expires_at: DateTime<Utc>,
}

/// Insert a BGS session token (valid for 24 hours).
pub async fn insert<'e, E>(
    executor: E,
    sso_id: &[u8],
    account_id: i64,
    battle_tag: &str,
    build: Option<i32>,
    platform: Option<&str>,
    locale: Option<&str>,
) -> Result<(), DbError>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query!(
        "INSERT INTO bgs_sessions (sso_id, account_id, battle_tag, build, platform, locale, expires_at) VALUES ($1, $2, $3, $4, $5, $6, NOW() + INTERVAL '24 hours')",
        sso_id,
        account_id,
        battle_tag,
        build,
        platform,
        locale,
    )
    .execute(executor)
    .await?;
    Ok(())
}

/// Look up a valid (non-expired) BGS session by SSO ID.
pub async fn find_valid<'e, E>(
    executor: E,
    sso_id: &[u8],
) -> Result<Option<BgsSessionRow>, DbError>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    let row = sqlx::query_as!(
        BgsSessionRow,
        "SELECT sso_id, account_id, battle_tag, build, platform, locale, expires_at FROM bgs_sessions WHERE sso_id = $1 AND expires_at > NOW()",
        sso_id,
    )
    .fetch_optional(executor)
    .await?;
    Ok(row)
}
