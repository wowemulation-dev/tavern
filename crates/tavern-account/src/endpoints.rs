// SPDX-License-Identifier: AGPL-3.0-only

//! Non-account HTTP surfaces hosted by `account-server`.
//!
//! Covers the Nydus web API paths used by the game client and desktop tools,
//! the Blizzard API entitlement endpoint, and the telemetry ingestion
//! endpoints. The same router serves every host name, so the Battle.net,
//! Blizzard, and Chinese (`battlenet.com.cn` / `blizzard.cn` / `blzstatic.cn`)
//! variants resolve to the same handlers once DNS points at Tavern.

use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;

/// Nydus App configuration (`GET /App/{product}/setup/app`).
///
/// The client expects a JSON configuration object; Tavern returns the
/// product and region and leaves product-specific fields to defaults.
pub async fn nydus_setup_app(
    State(state): State<Arc<AppState>>,
    Path(product): Path<String>,
) -> Json<serde_json::Value> {
    tracing::info!(%product, "Nydus app setup config");
    Json(serde_json::json!({
        "product": product,
        "region": state.region,
    }))
}

/// Nydus error reporting (`GET/POST /App/{product}/setup/error/{code}`).
///
/// Telemetry only; acknowledged without storing the report.
pub async fn nydus_error(Path((product, code)): Path<(String, String)>) -> StatusCode {
    tracing::debug!(%product, %code, "Nydus error report");
    StatusCode::NO_CONTENT
}

/// BGS key fingerprint / cert bundle endpoint
/// (`GET /Bnet/{locale}/client/bgs-key-fingerprint`).
///
/// Serves the file named by `BGS_KEY_FINGERPRINT_PATH` (the signed cert
/// bundle used by the client's TLS pinning fallback). Returns 404 when no
/// bundle is configured.
pub async fn bgs_key_fingerprint(State(state): State<Arc<AppState>>) -> Response {
    let Some(path) = state.bgs_key_fingerprint_path.as_deref() else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "key fingerprint bundle not configured"})),
        )
            .into_response();
    };
    match tokio::fs::read(path).await {
        Ok(bytes) => ([(header::CONTENT_TYPE, "application/octet-stream")], bytes).into_response(),
        Err(e) => {
            tracing::warn!(path, error = %e, "failed to read BGS key fingerprint bundle");
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({"error": "key fingerprint bundle unavailable"})),
            )
                .into_response()
        }
    }
}

/// Minimal JSON response for Nydus WoW client endpoints whose web payload
/// is not modelled.
pub async fn nydus_json() -> Json<serde_json::Value> {
    Json(serde_json::json!({}))
}

/// Minimal HTML page for Nydus browser surfaces (checkout, support, store).
pub async fn nydus_page() -> Html<&'static str> {
    Html(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>Tavern</title></head><body><main><h1>Tavern</h1>\
         <p>Service page is not available.</p></main></body></html>",
    )
}

/// Telemetry ingestion (`POST /data` on `telemetry-in.*`, `POST /collect`
/// on `rum.*`). Payloads are accepted and discarded.
pub async fn telemetry_ingest(body: Bytes) -> StatusCode {
    tracing::debug!(bytes = body.len(), "telemetry payload accepted");
    StatusCode::NO_CONTENT
}

#[derive(Deserialize)]
pub struct OwnedLicenseIdsRequest {
    #[serde(rename = "licenseIds", default)]
    license_ids: Vec<i64>,
}

/// `POST /Client/EntitlementService/v1/GetOwnedLicenseIds`.
///
/// Requires a Bearer access token issued by the OAuth server with the
/// `commerce.entitlements.basic` scope. Returns the requested candidate
/// license IDs that the account owns according to `account_licenses`.
pub async fn get_owned_license_ids(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<OwnedLicenseIdsRequest>,
) -> Response {
    let Some(token) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    else {
        return json_error(
            StatusCode::UNAUTHORIZED,
            "invalid_token",
            "missing bearer token",
        );
    };
    if state.signing_key_pem.is_empty() {
        return json_error(
            StatusCode::UNAUTHORIZED,
            "invalid_token",
            "signing key unavailable",
        );
    }
    let keypair =
        match tavern_core::jwt::Keypair::from_pkcs8_pem("tavern-1", &state.signing_key_pem) {
            Ok(k) => k,
            Err(e) => {
                tracing::warn!(error = %e, "entitlement signing key invalid");
                return json_error(
                    StatusCode::UNAUTHORIZED,
                    "invalid_token",
                    "signing key unavailable",
                );
            }
        };
    let keys = tavern_core::jwt::SigningKeys::single(keypair);
    let claims = match tavern_core::jwt::verify(token, &state.issuer_url, &keys.jwks()) {
        Ok(c) => c,
        Err(e) => {
            return json_error(
                StatusCode::UNAUTHORIZED,
                "invalid_token",
                &format!("token verification failed: {e}"),
            );
        }
    };
    if !claims
        .scope
        .split_whitespace()
        .any(|s| s == "commerce.entitlements.basic")
    {
        return json_error(
            StatusCode::FORBIDDEN,
            "insufficient_scope",
            "commerce.entitlements.basic scope required",
        );
    }
    let Ok(account_id) = claims.sub.parse::<i64>() else {
        return json_error(
            StatusCode::UNAUTHORIZED,
            "invalid_token",
            "token subject is not an account id",
        );
    };
    if req.license_ids.is_empty() {
        return Json(serde_json::json!({"ownedLicenseIds": []})).into_response();
    }
    let licenses = match tavern_db::account_licenses::find_by_account(&state.pool, account_id).await
    {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!(error = %e, "entitlement license lookup failed");
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "server_error",
                "license lookup failed",
            );
        }
    };
    let owned: std::collections::HashSet<i64> =
        licenses.into_iter().map(|l| l.license_id).collect();
    let owned_license_ids: Vec<i64> = req
        .license_ids
        .into_iter()
        .filter(|id| owned.contains(id))
        .collect();
    Json(serde_json::json!({
        "ownedLicenseIds": owned_license_ids,
    }))
    .into_response()
}

fn json_error(status: StatusCode, error: &str, description: &str) -> Response {
    (
        status,
        Json(serde_json::json!({"error": error, "error_description": description})),
    )
        .into_response()
}
