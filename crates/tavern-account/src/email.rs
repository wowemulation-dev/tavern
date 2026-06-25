// SPDX-License-Identifier: AGPL-3.0-only

//! Welcome email and email verification with locale support.
//!
//! Emails are localized per the account's locale (resolved from country code
//! during registration). See `docs/plan.md` § Locale and Regionalization.

use axum::extract::{Query, State};
use axum::response::{IntoResponse, Redirect};
use lettre::message::{Mailbox, MultiPart};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use std::sync::Arc;

/// Send a welcome email localized to the account's locale.
pub async fn send_welcome_email(
    smtp_host: &str,
    smtp_port: u16,
    smtp_from: &str,
    to_email: &str,
    account_id: i64,
    account_server_url: &str,
    locale: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let from: Mailbox = smtp_from.parse()?;
    let to: Mailbox = format!("<{to_email}>").parse()?;

    let verify_url = format!("{account_server_url}/api/email/confirm?account_id={account_id}");
    let (subject, plain, html) =
        localized_welcome(locale, to_email, &verify_url, account_server_url);

    let email = Message::builder()
        .from(from)
        .to(to)
        .subject(subject)
        .multipart(MultiPart::alternative_plain_html(plain, html))?;

    let mailer = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(smtp_host)
        .port(smtp_port)
        .build();

    mailer.send(email).await?;
    tracing::info!(account_id, to_email, locale, "welcome email sent");
    Ok(())
}

/// HTML template with placeholder substitution.
fn email_html(
    title: &str,
    _body: &str,
    verify_label: &str,
    verify_url: &str,
    footer: &str,
) -> String {
    format!(
        r#"<!doctype html>
<html>
<body style="background:#15171e;color:#d5d7dd;font-family:sans-serif;padding:40px">
<center>
  <table width="600" style="text-align:left">
    <tr><td style="font-size:14px;line-height:24px;padding-bottom:24px">{title}</td></tr>
    <tr><td style="padding:12px 0">
      <a href="{verify_url}" style="background:#00aeff;color:#fff;
         text-decoration:none;padding:12px 24px;border-radius:4px;
         font-weight:600;display:inline-block">{verify_label}</a>
    </td></tr>
    <tr><td style="font-size:12px;color:#9fb3c8;padding-top:24px">{footer}</td></tr>
  </table>
</center>
</body>
</html>"#
    )
}

/// Country code (ISO 3166-1 alpha-3) to locale mapping.
pub fn country_to_locale(country_alpha3: &str) -> &str {
    match country_alpha3 {
        "KOR" => "koKR",
        "DEU" | "AUT" | "CHE" => "deDE",
        "GBR" => "enGB",
        _ => "enUS",
    }
}

/// Return localized (subject, plain_text, html) for the welcome email.
fn localized_welcome(
    locale: &str,
    to_email: &str,
    verify_url: &str,
    server_url: &str,
) -> (String, String, String) {
    match locale {
        "deDE" => {
            let subject = "Tavern Konto - E-Mail-Adresse bestätigen".into();
            let title_html = format!(
                "Hallo,<br><br>\
                 Ein <b>Tavern</b>-Konto wurde für folgende E-Mail-Adresse erstellt:<br><br>\
                 <b>{to_email}</b><br><br>\
                 Bitte bestätigen Sie Ihre E-Mail-Adresse, indem Sie auf den untenstehenden Link klicken."
            );
            let plain = format!(
                "Hallo,\n\nEin Tavern-Konto wurde für {to_email} erstellt.\n\n\
                 Bestätigen: {verify_url}\n\n\
                 Falls Sie dieses Konto nicht erstellt haben, ignorieren Sie diese E-Mail.\n\n\
                 Vielen Dank,\nTavern"
            );
            let footer_html = format!(
                "Oder besuchen Sie:<br>\
                 <a href=\"{verify_url}\" style=\"color:#148eff\">{verify_url}</a><br><br>\
                 Sie können Ihr Konto jederzeit unter<br>\
                 <a href=\"{server_url}\" style=\"color:#148eff\">Tavern Kontoverwaltung</a> verwalten.<br><br>\
                 Falls Sie dieses Konto nicht erstellt haben, ignorieren Sie diese E-Mail.<br><br>\
                 Vielen Dank,<br><b>Tavern</b>"
            );
            (
                subject,
                plain,
                email_html(
                    &title_html,
                    "",
                    "E-Mail bestätigen",
                    verify_url,
                    &footer_html,
                ),
            )
        }
        "koKR" => {
            let subject = "Tavern 계정 - 이메일 인증".into();
            let title_html = format!(
                "안녕하세요,<br><br>\
                 다음 이메일 주소로 <b>Tavern</b> 계정이 생성되었습니다:<br><br>\
                 <b>{to_email}</b><br><br>\
                 아래 링크를 클릭하여 이메일 주소를 인증해 주세요."
            );
            let plain = format!(
                "안녕하세요,\n\n{to_email} 님의 Tavern 계정이 생성되었습니다.\n\n\
                 인증: {verify_url}\n\n\
                 본인이 생성하지 않은 경우 이 메일을 무시하십시오.\n\n\
                 감사합니다,\nTavern"
            );
            let footer_html = format!(
                "또는 다음 링크를 방문하세요:<br>\
                 <a href=\"{verify_url}\" style=\"color:#148eff\">{verify_url}</a><br><br>\
                 <a href=\"{server_url}\" style=\"color:#148eff\">Tavern 계정 관리</a>에서<br>\
                 언제든지 계정을 관리할 수 있습니다.<br><br>\
                 본인이 생성하지 않은 경우 이 메일을 무시하십시오.<br><br>\
                 감사합니다,<br><b>Tavern</b>"
            );
            (
                subject,
                plain,
                email_html(&title_html, "", "이메일 인증", verify_url, &footer_html),
            )
        }
        _ => {
            // enUS / enGB / fallback
            let subject = "Tavern Account - Verify Your Email".into();
            let title_html = format!(
                "Hello,<br><br>\
                 A <b>Tavern</b> account has been created for the following email:<br><br>\
                 <b>{to_email}</b><br><br>\
                 To complete your registration, please verify your email address by \
                 clicking the link below."
            );
            let plain = format!(
                "Hello,\n\nA Tavern account was created for {to_email}.\n\n\
                 Verify: {verify_url}\n\n\
                 If you did not create this account, ignore this email.\n\n\
                 Thank you,\nTavern"
            );
            let footer_html = format!(
                "Or visit:<br>\
                 <a href=\"{verify_url}\" style=\"color:#148eff\">{verify_url}</a><br><br>\
                 You can manage your account at any time at<br>\
                 <a href=\"{server_url}\" style=\"color:#148eff\">Tavern Account Management</a>.<br><br>\
                 If you did not create this account, you can ignore this email.<br><br>\
                 Thank you,<br><b>Tavern</b>"
            );
            (
                subject,
                plain,
                email_html(&title_html, "", "Verify Email", verify_url, &footer_html),
            )
        }
    }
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
pub async fn email_confirm(
    State(state): State<Arc<crate::AppState>>,
    Query(params): Query<EmailConfirmParams>,
) -> axum::response::Response {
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
    fn locale_from_country() {
        assert_eq!(country_to_locale("KOR"), "koKR");
        assert_eq!(country_to_locale("DEU"), "deDE");
        assert_eq!(country_to_locale("USA"), "enUS");
        assert_eq!(country_to_locale("THA"), "enUS"); // fallback
    }

    #[test]
    fn mailbox_parsing_works() {
        let m: Mailbox = "noreply@wowemu.dev".parse().unwrap();
        assert_eq!(m.to_string(), "noreply@wowemu.dev");
    }
}
