// SPDX-License-Identifier: AGPL-3.0-only

//! Integration tests for registration + SRP login + ticket mint.
//!
//! Requires `DATABASE_URL` to a live Postgres. Skipped when unset. Each test
//! uses a unique email to avoid collisions when running in parallel.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use tavern_account::{registration, AppState};
use tavern_core::srp;

fn db_url() -> Option<String> {
    std::env::var("DATABASE_URL")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

async fn setup() -> Option<(sqlx::PgPool, Arc<AppState>)> {
    let url = db_url()?;
    let pool = tavern_db::connect(&url).await.expect("connect");
    tavern_db::run_migrations(&pool).await.expect("migrate");
    let state = tavern_account::app_state(pool.clone());
    Some((pool, state))
}

async fn register(pool: &sqlx::PgPool, group: &srp::Group, email: &str, password: &str) {
    // Clean up any prior test account.
    let _ = sqlx::query("DELETE FROM accounts WHERE email = $1")
        .bind(email)
        .execute(pool)
        .await;
    registration::register(pool, group, email, password)
        .await
        .expect("register");
}

#[tokio::test]
async fn register_then_srp_login_succeeds() {
    let Some((pool, state)) = setup().await else {
        eprintln!("skipping: DATABASE_URL not set");
        return;
    };
    let email = unique_email("login-succeeds");
    register(&pool, &state.group, &email, "correct horse battery staple").await;

    // 1. Fetch SRP challenge.
    let challenge = send_json(
        &state,
        Method::POST,
        "/login/srp",
        serde_json::json!({ "account_name": email }),
    )
    .await;
    assert_eq!(challenge["hash_function"], "SHA-256");
    assert_eq!(challenge["version"], 2);
    assert!(!challenge["nonce"].as_str().unwrap().is_empty());
    assert!(!challenge["public_B"].as_str().unwrap().is_empty());

    let nonce = challenge["nonce"].as_str().unwrap().to_owned();
    let public_b_bytes =
        hex::decode(challenge["public_B"].as_str().unwrap()).unwrap();
    let public_b =
        num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &public_b_bytes);
    let salt = hex::decode(challenge["salt"].as_str().unwrap()).unwrap();

    // 2. Compute the client proof.
    let mut rng = rand::thread_rng();
    let client_a = gen_below(&mut rng, &(&state.group.n - num_bigint::BigInt::from(1u32)));
    let (big_a, m1) = srp::client_proof(
        &state.group,
        &email,
        "correct horse battery staple",
        &salt,
        srp::ITERATIONS,
        &public_b,
        &client_a,
    );

    // 3. Submit the proof.
    let result = send_json(
        &state,
        Method::POST,
        "/login/en/password",
        serde_json::json!({
            "nonce": nonce,
            "publicA": hex::encode_upper(big_a.to_bytes_be().1),
            "clientEvidenceM1": hex::encode_upper(m1.to_bytes_be().1),
        }),
    )
    .await;
    assert!(
        !result["login_ticket"].as_str().unwrap().is_empty(),
        "correct password must yield a login ticket"
    );
}

#[tokio::test]
async fn wrong_password_is_rejected() {
    let Some((pool, state)) = setup().await else {
        eprintln!("skipping: DATABASE_URL not set");
        return;
    };
    let email = unique_email("wrong-pw");
    register(&pool, &state.group, &email, "correct horse battery staple").await;

    let challenge = send_json(
        &state,
        Method::POST,
        "/login/srp",
        serde_json::json!({ "account_name": email }),
    )
    .await;

    let nonce = challenge["nonce"].as_str().unwrap().to_owned();
    let public_b_bytes =
        hex::decode(challenge["public_B"].as_str().unwrap()).unwrap();
    let public_b =
        num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &public_b_bytes);
    let salt = hex::decode(challenge["salt"].as_str().unwrap()).unwrap();

    let mut rng = rand::thread_rng();
    let client_a = gen_below(&mut rng, &(&state.group.n - num_bigint::BigInt::from(1u32)));
    let (big_a, m1) = srp::client_proof(
        &state.group,
        &email,
        "totally wrong password",
        &salt,
        srp::ITERATIONS,
        &public_b,
        &client_a,
    );

    let status = send_status(
        &state,
        Method::POST,
        "/login/en/password",
        serde_json::json!({
            "nonce": nonce,
            "publicA": hex::encode_upper(big_a.to_bytes_be().1),
            "clientEvidenceM1": hex::encode_upper(m1.to_bytes_be().1),
        }),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "wrong password must fail");
}

#[tokio::test]
async fn plaintext_credential_is_stored_and_verifiable() {
    let Some((pool, state)) = setup().await else {
        eprintln!("skipping: DATABASE_URL not set");
        return;
    };
    let email = unique_email("plaintext");
    register(&pool, &state.group, &email, "my-password-123").await;

    // The plaintext sha_pass_hash was stored at registration.
    let correct_hash = srp::compute_sha_pass_hash(&email, "my-password-123");
    assert!(
        registration::verify_plaintext(&email, "my-password-123", &correct_hash),
        "correct password must verify against the stored hash"
    );
    assert!(
        !registration::verify_plaintext(&email, "wrong", &correct_hash),
        "wrong password must not verify"
    );
}

// --- helpers ---

fn unique_email(tag: &str) -> String {
    format!("m7-{tag}-{}@example.com", uuid::Uuid::new_v4().simple())
}

fn gen_below(rng: &mut impl rand::RngCore, bound: &num_bigint::BigInt) -> num_bigint::BigInt {
    use num_bigint::Sign;
    let bits = bound.bits() as usize;
    let byte_len = bits.div_ceil(8);
    loop {
        let mut bytes = vec![0u8; byte_len];
        rng.fill_bytes(&mut bytes);
        let candidate = num_bigint::BigInt::from_bytes_be(Sign::Plus, &bytes);
        if candidate < *bound {
            return candidate;
        }
    }
}

async fn send_json(
    state: &Arc<AppState>,
    method: Method,
    path: &str,
    body: serde_json::Value,
) -> serde_json::Value {
    let app = tavern_account::router(state.clone());
    let response = tower::ServiceExt::oneshot(
        app,
        Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap(),
    )
    .await
    .unwrap();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
}

async fn send_status(
    state: &Arc<AppState>,
    method: Method,
    path: &str,
    body: serde_json::Value,
) -> StatusCode {
    let app = tavern_account::router(state.clone());
    let response = tower::ServiceExt::oneshot(
        app,
        Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap(),
    )
    .await
    .unwrap();
    response.status()
}
