// SPDX-License-Identifier: AGPL-3.0-only

//! Repository for `account_licenses` — the per-account game license grants
//! returned by `AccountService.GetLicenses` (method 32).

use sqlx::PgPool;

/// A license row as stored in the database.
#[derive(Debug, Clone)]
pub struct LicenseRow {
    pub license_id: i64,
    pub level: String,
}

/// Find all licenses for an account.
pub async fn find_by_account(pool: &PgPool, account_id: i64) -> Result<Vec<LicenseRow>, sqlx::Error> {
    sqlx::query_as!(
        LicenseRow,
        "SELECT license_id, level FROM account_licenses WHERE account_id = $1 ORDER BY license_id",
        account_id
    )
    .fetch_all(pool)
    .await
}
