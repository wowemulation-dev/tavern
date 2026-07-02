// SPDX-License-Identifier: AGPL-3.0-only

//! `account-server` binary.
//!
//! Replaces `account.battle.net` + bnetserver. Loads config, connects to
//! Postgres, mounts the account service router (bnet login, web login,
//! management API, UI), and serves on `BIND_ADDR`.
//!
//! # Environment
//!
//! - `DATABASE_URL` — Postgres connection string (required).
//! - `BIND_ADDR` — socket address to bind (default `127.0.0.1:8080`).

use axum::Router;
use axum::routing::get;
use tavern_core::Config;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config = Config::from_env()?;
    tracing::info!(bind = %config.bind_addr, "starting account-server");

    let pool = tavern_db::connect(&config.database_url).await?;
    tavern_db::run_migrations(&pool).await?;

    let signing_key_pem = std::fs::read_to_string(&config.signing_key_path).unwrap_or_else(|_| {
        tracing::warn!(
            "no signing key at {}, tickets will use empty key",
            config.signing_key_path.display()
        );
        String::new()
    });

    let state = tavern_account::app_state_with_region(pool, signing_key_pem, &config.region);

    let app = Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .merge(tavern_account::router(state));

    let listener = tokio::net::TcpListener::bind(&config.bind_addr).await?;
    tracing::info!("listening on {}", config.bind_addr);
    axum::serve(listener, app).await?;

    Ok(())
}

async fn health() -> &'static str {
    "ok"
}

async fn ready() -> &'static str {
    "ready"
}
