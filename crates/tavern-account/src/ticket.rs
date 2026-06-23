// SPDX-License-Identifier: AGPL-3.0-only

//! Login ticket minting: the shared backend every transport delegates to.
//!
//! `mint_login_ticket` creates an opaque, one-time service ticket bound to an
//! account. The OAuth authorize endpoint (M9) and the bnetserver (M8) both
//! consume it to bridge an authenticated login into the next flow step.

use chrono::{Duration, Utc};
use tavern_core::ServiceTicket;
use tavern_db::service_tickets;

use crate::{registration, AccountError};

/// Mint a one-time login ticket for the given account. The ticket expires after
/// 5 minutes and is consumed atomically by the first caller that validates it.
pub async fn mint_login_ticket(
    pool: &sqlx::PgPool,
    account_id: i64,
) -> Result<String, AccountError> {
    let ticket = registration::random_ticket();
    service_tickets::insert(
        pool,
        &ServiceTicket {
            st: ticket.clone(),
            account_id,
            region: 0,
            expires_at: Utc::now() + Duration::minutes(5),
            used: false,
        },
    )
    .await?;
    Ok(ticket)
}

/// Consume a one-time login ticket. Returns the account id on success, or
/// `None` if the ticket is missing, expired, or already used.
pub async fn consume_login_ticket(
    pool: &sqlx::PgPool,
    st: &str,
) -> Result<Option<i64>, AccountError> {
    let ticket = service_tickets::consume(pool, st).await?;
    Ok(ticket.map(|t| t.account_id))
}
