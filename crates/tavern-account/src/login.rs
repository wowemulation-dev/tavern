// SPDX-License-Identifier: AGPL-3.0-only

//! Browser SRP login handlers.
//!
//! Implements the web-login flow: `POST /login/srp` → challenge, `POST
//! /login/{locale}/password` → proof verification + ticket mint. An in-memory
//! challenge store correlates the challenge to the proof via a nonce.

use axum::extract::{Path, State};
use axum::Json;
use num_bigint::BigInt;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

use tavern_core::srp::{self, ServerSession};
use tavern_db::{accounts, credentials};

use crate::{ticket, AccountError, AppState};

// --- Request / response types ---

#[derive(Debug, Deserialize)]
pub struct SrpChallengeRequest {
    pub account_name: String,
}

#[derive(Debug, Serialize)]
pub struct SrpChallengeResponse {
    pub nonce: String,
    pub modulus: String,
    pub generator: String,
    pub hash_function: String,
    pub version: u8,
    pub iterations: u32,
    pub username: String,
    pub salt: String,
    #[serde(rename = "public_B")]
    pub public_b: String,
}

#[derive(Debug, Deserialize)]
pub struct SrpProofRequest {
    pub nonce: String,
    #[serde(rename = "publicA")]
    pub public_a: String,
    #[serde(rename = "clientEvidenceM1")]
    pub client_evidence_m1: String,
}

#[derive(Debug, Serialize)]
pub struct SrpProofResponse {
    pub login_ticket: String,
}

// --- Handlers ---

/// Issue an SRP challenge for the given account name (email).
pub async fn srp_challenge(
    State(state): State<Arc<AppState>>,
    Json(req): Json<SrpChallengeRequest>,
) -> Result<Json<SrpChallengeResponse>, AccountError> {
    let account =
        accounts::find_by_email(&state.pool, &req.account_name)
            .await?
            .ok_or(AccountError::NotFound)?;

    let cred = credentials::find_by_account_id(&state.pool, account.id)
        .await?
        .ok_or(AccountError::NotFound)?;

    let verifier = BigInt::from_bytes_be(num_bigint::Sign::Plus, &cred.srp_verifier);

    let mut rng = rand::thread_rng();
    let session = ServerSession::new(&state.group, &verifier, &mut rng);

    let public_b = session.public_b().clone();
    let nonce = Uuid::new_v4().simple().to_string();

    state
        .challenges
        .lock()
        .expect("challenges mutex poisoned")
        .insert(
            nonce.clone(),
            crate::PendingChallenge {
                session,
                account_id: account.id,
                expires_at: Instant::now() + std::time::Duration::from_secs(120),
            },
        );

    Ok(Json(SrpChallengeResponse {
        nonce,
        modulus: state.modulus_hex.clone(),
        generator: "2".to_string(),
        hash_function: "SHA-256".to_string(),
        version: 2,
        iterations: cred.srp_iterations as u32,
        username: srp::srp_username(&account.email),
        salt: hex::encode_upper(&cred.srp_salt),
        public_b: hex::encode_upper(&public_b.to_bytes_be().1),
    }))
}

/// Verify the client's SRP proof and mint a login ticket on success.
pub async fn srp_proof(
    State(state): State<Arc<AppState>>,
    Path(_locale): Path<String>,
    Json(req): Json<SrpProofRequest>,
) -> Result<Json<SrpProofResponse>, AccountError> {
    let public_a = parse_hex_bigint(&req.public_a)?;
    let client_m1 = parse_hex_bigint(&req.client_evidence_m1)?;

    let pending = {
        let mut challenges = state.challenges.lock().expect("challenges mutex poisoned");
        challenges.remove(&req.nonce)
    };

    let pending = pending.ok_or(AccountError::ChallengeExpired)?;
    let mut pending = pending;
    if pending.expires_at < Instant::now() {
        return Err(AccountError::ChallengeExpired);
    }

    let account_id = pending.account_id;
    pending
        .session
        .verify(&public_a, &client_m1)
        .ok_or(AccountError::InvalidCredentials)?;

    let login_ticket = ticket::mint_login_ticket(&state.pool, account_id).await?;

    tracing::info!(account_id, "SRP login succeeded");
    Ok(Json(SrpProofResponse { login_ticket }))
}

fn parse_hex_bigint(hex_str: &str) -> Result<BigInt, AccountError> {
    let bytes = hex::decode(hex_str).map_err(|_| AccountError::InvalidHex)?;
    Ok(BigInt::from_bytes_be(num_bigint::Sign::Plus, &bytes))
}
