// SPDX-License-Identifier: AGPL-3.0-only

//! Server-rendered UI pages (`askama` templates).
//!
//! M10 provides the login page and the account dashboard. Both are simple HTML
//! with inline styles matching the Battle.net dark theme. The login page has
//! minimal JS for the SRP flow; the dashboard includes a password-change form.

use std::sync::Arc;

use askama::Template;
use axum::extract::{Path, State};
use axum::response::{Html, IntoResponse, Response};

use tavern_db::accounts;

use crate::AccountError;

/// The login page template.
#[derive(Template)]
#[template(path = "login.html")]
pub struct LoginPage {
    pub srp6a_js: String,
}

/// The landing page template.
#[derive(Template)]
#[template(path = "landing.html")]
pub struct LandingPage;

/// The account dashboard template.
#[derive(Template)]
#[template(path = "dashboard.html")]
pub struct DashboardPage {
    pub account_id: i64,
    pub battletag: String,
    pub email: String,
    pub country_code: String,
    pub region: String,
    pub game_accounts: Vec<GameAccountView>,
}

pub struct GameAccountView {
    pub name: String,
    pub expansion: u32,
}

/// `GET /` — landing page with sign-in and registration links.
pub async fn landing() -> impl IntoResponse {
    Html(LandingPage.render().unwrap_or_default())
}

/// `GET /login/{locale}/` — the browser login page.
pub async fn login_page(
    State(_state): State<Arc<crate::AppState>>,
    Path(_locale): Path<String>,
) -> impl IntoResponse {
    Html(
        LoginPage {
            srp6a_js: include_str!("../static/srp6a.js").to_string(),
        }
        .render()
        .unwrap_or_default(),
    )
}

/// `GET /login/{locale}/password` — the password entry page.
///
/// Sets the `bnet.pam` cookie (matching the capture: `base64|PASSWORD`).
pub async fn password_page() -> impl IntoResponse {
    use crate::login::set_cookie;

    let mut resp = Html(
        LoginPage {
            srp6a_js: include_str!("../static/srp6a.js").to_string(),
        }
        .render()
        .unwrap_or_default(),
    )
    .into_response();
    let headers = resp.headers_mut();
    // bnet.pam: <random-base64>|PASSWORD (capture shows "PASSWORD" as the page type).
    let pam_payload = base64_pam_payload();
    set_cookie(
        headers,
        "bnet.pam",
        &format!("{pam_payload}|PASSWORD"),
        "/login",
        31_536_000,
        "",
    );
    resp
}

/// Generate a random base64 string for the `bnet.pam` cookie payload.
fn base64_pam_payload() -> String {
    use base64::Engine;
    use rand::RngCore;
    let mut bytes = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut bytes);
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// `GET /overview` — the account dashboard. Redirects to login if
/// unauthenticated.
pub async fn dashboard(
    State(state): State<Arc<crate::AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Response, AccountError> {
    // Resolve account from SESSIONID cookie or X-Account-Id header.
    let account_id = if let Ok(id) = crate::session::resolve_session(&state, &headers).await {
        id
    } else if let Some(id) = headers
        .get("x-account-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<i64>().ok())
    {
        id
    } else {
        return Ok(axum::response::Redirect::to("/login/en/").into_response());
    };

    let account = accounts::find_by_id(&state.pool, account_id)
        .await?
        .ok_or(AccountError::NotFound)?;

    let game_accounts = sqlx::query!(
        "SELECT name FROM game_accounts WHERE account_id = $1 ORDER BY id",
        account.id,
    )
    .fetch_all(&state.pool)
    .await?;

    let page = DashboardPage {
        account_id: account.id,
        battletag: account.battletag,
        email: account.email,
        country_code: account.country_code,
        region: match account.region {
            1 => "EU".to_string(),
            2 => "KR".to_string(),
            3 => "TW".to_string(),
            _ => "US".to_string(),
        },
        game_accounts: game_accounts
            .into_iter()
            .map(|r| GameAccountView {
                name: r.name,
                expansion: 4,
            })
            .collect(),
    };

    Ok(Html(page.render().unwrap_or_default()).into_response())
}
