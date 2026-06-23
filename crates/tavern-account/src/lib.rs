// SPDX-License-Identifier: AGPL-3.0-only

//! Account management service.
//!
//! Exposes an `axum` router implementing the `account.battle.net` login surface.
//! Registration stores dual credentials (BnetSRP6v2 + plaintext sha_pass_hash)
//! so any client line can authenticate. The shared ticket-mint backend bridges
//! login into the OAuth authorize flow.
//!
//! Milestone 7 adds registration, ticket minting, and browser SRP login. The
//! game-client bnet transport (M8), the management API/UI (M10), and the
//! registration multi-step flow (M10) come later.

pub mod login;
pub mod registration;
pub mod ticket;

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use tavern_core::srp::{Group, ServerSession};

/// Shared application state injected into every handler.
pub struct AppState {
    /// The Postgres connection pool.
    pub pool: sqlx::PgPool,
    /// The SRP6a group (modulus, generator).
    pub group: Group,
    /// The modulus as uppercase hex, precomputed for challenge responses.
    pub modulus_hex: String,
    /// Pending SRP challenges, keyed by nonce.
    pub challenges: Mutex<HashMap<String, PendingChallenge>>,
}

/// A pending SRP challenge awaiting the client's proof.
pub struct PendingChallenge {
    pub session: ServerSession,
    pub account_id: i64,
    pub expires_at: Instant,
}

/// Build the account-service router.
pub fn router(state: std::sync::Arc<AppState>) -> Router {
    Router::new()
        .route("/login/srp", post(login::srp_challenge))
        .route("/login/{locale}/password", post(login::srp_proof))
        .with_state(state)
}

/// Construct shared application state from a pool.
pub fn app_state(pool: sqlx::PgPool) -> std::sync::Arc<AppState> {
    let group = Group::battle_net_v2();
    let modulus_hex = hex::encode_upper(group.n.to_bytes_be().1);
    std::sync::Arc::new(AppState {
        pool,
        group,
        modulus_hex,
        challenges: Mutex::new(HashMap::new()),
    })
}

/// Errors returned by the account service.
#[derive(Debug, thiserror::Error)]
pub enum AccountError {
    #[error("account not found")]
    NotFound,

    #[error("invalid credentials")]
    InvalidCredentials,

    #[error("challenge expired or not found")]
    ChallengeExpired,

    #[error("invalid request: {0}")]
    BadRequest(String),

    #[error("invalid hex in SRP proof")]
    InvalidHex,

    #[error("database error: {0}")]
    Database(#[from] tavern_db::DbError),
}

impl From<sqlx::Error> for AccountError {
    fn from(e: sqlx::Error) -> Self {
        Self::Database(e.into())
    }
}

impl IntoResponse for AccountError {
    fn into_response(self) -> Response {
        let status = match &self {
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::InvalidCredentials | Self::ChallengeExpired => StatusCode::UNAUTHORIZED,
            Self::BadRequest(_) | Self::InvalidHex => StatusCode::BAD_REQUEST,
            Self::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (
            status,
            Json(serde_json::json!({ "error": self.to_string() })),
        )
            .into_response()
    }
}
