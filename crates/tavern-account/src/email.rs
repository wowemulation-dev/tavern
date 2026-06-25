// SPDX-License-Identifier: AGPL-3.0-only

//! Welcome email and email verification.
//!
//! Uses `lettre` to send a welcome email via SMTP after account creation.
//! The email contains an account-verification link. Visiting the link marks
//! `email_verified = true` on the account.

use axum::response::IntoResponse;
use lettre::message::Mailbox;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

/// Send a welcome email to the newly registered account.
///
/// The email includes a verification link that the user must visit to mark
/// their email as verified. The link is a simple ticket-based redirect.
pub async fn send_welcome_email(
    smtp_host: &str,
    smtp_port: u16,
    smtp_from: &str,
    to_email: &str,
    account_id: i64,
    account_server_url: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let from: Mailbox = smtp_from.parse()?;
    let to: Mailbox = format!("<{to_email}>").parse()?;

    let verify_url = format!("{account_server_url}/api/email/confirm?account_id={account_id}");

    let body = format!(
        "Welcome to Tavern!\n\n\
         Your account has been created. Please verify your email address \
         by visiting this link:\n\n{verify_url}\n\n\
         If you did not create this account, you can ignore this email.\n"
    );

    let email = Message::builder()
        .from(from)
        .to(to)
        .subject("Welcome to Tavern — Verify your email")
        .body(body)?;

    let mailer = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(smtp_host)
        .port(smtp_port)
        .build();

    mailer.send(email).await?;

    tracing::info!(account_id, to_email, "welcome email sent");
    Ok(())
}

/// Mark an account's email as verified.
pub async fn verify_email(pool: &sqlx::PgPool, account_id: i64) -> Result<bool, sqlx::Error> {
    let result = sqlx::query!(
        "UPDATE accounts SET email_verified = true, updated_at = NOW() WHERE id = $1",
        account_id
    )
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// `GET /api/email/confirm` — email verification endpoint.
/// Marks the account's email as verified and redirects to the dashboard.
pub async fn email_confirm(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::AppState>>,
    axum::extract::Query(params): axum::extract::Query<EmailConfirmParams>,
) -> axum::response::Response {
    use axum::response::Redirect;

    let account_id: i64 = params.account_id;
    match verify_email(&state.pool, account_id).await {
        Ok(true) => {
            tracing::info!(account_id, "email verified");
            Redirect::to("/overview").into_response()
        }
        Ok(false) => (axum::http::StatusCode::NOT_FOUND, "Account not found").into_response(),
        Err(e) => {
            tracing::error!(error = %e, "email verification failed");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "Internal error",
            )
                .into_response()
        }
    }
}

#[derive(serde::Deserialize)]
pub struct EmailConfirmParams {
    account_id: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mailbox_parsing_works() {
        let m: Mailbox = "noreply@wowemu.dev".parse().unwrap();
        assert_eq!(m.to_string(), "noreply@wowemu.dev");

        let m: Mailbox = "<user@example.com>".parse().unwrap();
        assert_eq!(m.to_string(), "user@example.com");
    }
}
