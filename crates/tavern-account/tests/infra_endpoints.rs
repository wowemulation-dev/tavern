// SPDX-License-Identifier: AGPL-3.0-only

//! Tests for the E5 HTTP surfaces: Nydus paths, telemetry ingestion, the
//! entitlement endpoint, GeoIP headers, and CN-host routing.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use tavern_account::AppState;

const TEST_KEY_PEM: &str = include_str!("../../tavern-core/tests/data/test_key_pkcs8.pem");

fn state_with_key(key: &str) -> Arc<AppState> {
    let pool = sqlx::PgPool::connect_lazy("postgres://localhost/test").unwrap();
    tavern_account::app_state(pool, key.to_string())
}

async fn send(
    app: axum::Router,
    method: Method,
    path: &str,
    host: Option<&str>,
    headers: HeaderMap,
    body: Option<Vec<u8>>,
) -> axum::response::Response {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(h) = host {
        builder = builder.header(header::HOST, h);
    }
    let mut req = builder.body(Body::from(body.unwrap_or_default())).unwrap();
    *req.headers_mut() = headers;
    tower::ServiceExt::oneshot(app, req).await.unwrap()
}

async fn body_bytes(resp: axum::response::Response) -> Vec<u8> {
    resp.into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec()
}

#[tokio::test]
async fn geoip_serves_json_and_headers_on_cn_host() {
    let app = tavern_account::router(state_with_key(""));
    let resp = send(
        app,
        Method::GET,
        "/geoip",
        Some("nydus.battlenet.com.cn"),
        HeaderMap::new(),
        None,
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(resp.headers().get("x-geoip-region").is_some());
    assert!(resp.headers().get("x-geoip-country").is_some());
    let json: serde_json::Value = serde_json::from_slice(&body_bytes(resp).await).unwrap();
    assert!(json["datacenter_region"].is_string());
    assert_eq!(json["country_alpha2"], "US");
}

#[tokio::test]
async fn nydus_paths_are_served_for_com_and_net_hosts() {
    for host in ["nydus.battle.net", "nydus.battlenet.com.cn"] {
        let app = tavern_account::router(state_with_key(""));
        let resp = send(
            app,
            Method::GET,
            "/App/wow/setup/app",
            Some(host),
            HeaderMap::new(),
            None,
        )
        .await;
        assert_eq!(resp.status(), StatusCode::OK);
        let json: serde_json::Value = serde_json::from_slice(&body_bytes(resp).await).unwrap();
        assert_eq!(json["product"], "wow");

        let app = tavern_account::router(state_with_key(""));
        let resp = send(
            app,
            Method::POST,
            "/App/wow/setup/error/E123",
            Some(host),
            HeaderMap::new(),
            None,
        )
        .await;
        assert_eq!(resp.status(), StatusCode::NO_CONTENT);

        for path in [
            "/WoW/enUS/client/gametime",
            "/WoW/enUS/client/product-requirements-complete",
            "/WoW/enUS/client/transactions",
        ] {
            let app = tavern_account::router(state_with_key(""));
            let resp = send(app, Method::GET, path, Some(host), HeaderMap::new(), None).await;
            assert_eq!(resp.status(), StatusCode::OK, "{path}");
        }

        for path in [
            "/WoW/enUS/client/support/gvas",
            "/WoW/enUS/client/support/gvas-cannot-start",
            "/WoW/enUS/client/buy/bfa",
            "/Bnet/enUS/client/checkout",
            "/Bnet/enUS/client/checkoutnav",
        ] {
            let app = tavern_account::router(state_with_key(""));
            let resp = send(app, Method::GET, path, Some(host), HeaderMap::new(), None).await;
            assert_eq!(resp.status(), StatusCode::OK, "{path}");
            assert!(
                resp.headers()
                    .get(header::CONTENT_TYPE)
                    .is_some_and(|v| v.to_str().unwrap().starts_with("text/html"))
            );
        }

        let app = tavern_account::router(state_with_key(""));
        let resp = send(
            app,
            Method::GET,
            "/WoW/enUS/client/login/external?externalChallenge=login&app=wow",
            Some(host),
            HeaderMap::new(),
            None,
        )
        .await;
        assert!(resp.status().is_redirection());
    }
}

#[tokio::test]
async fn nydus_bgs_key_fingerprint_serves_configured_bundle() {
    let path = std::env::temp_dir().join(format!(
        "tavern-key-fingerprint-{}.bin",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::write(&path, b"TESTCERTBUNDLE").unwrap();
    // SAFETY: each test runs in its own nextest process; the state captures
    // the path at construction.
    unsafe { std::env::set_var("BGS_KEY_FINGERPRINT_PATH", &path) };
    let state = state_with_key("");
    let app = tavern_account::router(state);
    let resp = send(
        app,
        Method::GET,
        "/Bnet/zxx/client/bgs-key-fingerprint",
        Some("nydus.battlenet.com.cn"),
        HeaderMap::new(),
        None,
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/octet-stream"
    );
    assert_eq!(body_bytes(resp).await, b"TESTCERTBUNDLE");
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
async fn telemetry_ingest_accepts_data_and_collect() {
    for path in ["/data", "/collect"] {
        let app = tavern_account::router(state_with_key(""));
        let resp = send(
            app,
            Method::POST,
            path,
            Some("telemetry-in.battlenet.com.cn"),
            HeaderMap::new(),
            Some(vec![1, 2, 3, 4]),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::NO_CONTENT, "{path}");
    }
}

fn claims(issuer: &str, account_id: i64, scope: &str) -> tavern_core::jwt::Claims {
    let now = chrono::Utc::now().timestamp();
    tavern_core::jwt::Claims {
        sub: account_id.to_string(),
        iss: issuer.to_string(),
        iat: now,
        exp: now + 3600,
        jti: "test-entitlement-jwt".to_string(),
        scope: scope.to_string(),
        client_id: "a7f9b73e4e9c4e01a9c8056cddabff71".to_string(),
        battle_tag: "Test#1234".to_string(),
        country_code: "USA".to_string(),
        account_identifier: String::new(),
        first_name: None,
        last_name: None,
        birth_date: None,
        mobile_number: None,
        country_id: None,
        verified_email_address_flag: None,
        employee_flag: None,
        aud: None,
        azp: None,
        nonce: None,
        at_hash: None,
        client_roles: None,
        account_roles: None,
        authorities: None,
        programs: None,
        env: None,
        active: None,
        account_authorities: None,
        client_authorities: None,
        account_id: None,
        username: None,
    }
}

#[tokio::test]
async fn entitlement_endpoint_requires_bearer_scope_and_issuer() {
    let state = state_with_key(TEST_KEY_PEM);
    let keypair = tavern_core::jwt::Keypair::from_pkcs8_pem("tavern-1", TEST_KEY_PEM).unwrap();
    let req_body = br#"{"licenseIds":[]}"#.to_vec();

    // No Authorization header.
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, "application/json".parse().unwrap());
    let app = tavern_account::router(state.clone());
    let resp = send(
        app,
        Method::POST,
        "/Client/EntitlementService/v1/GetOwnedLicenseIds",
        Some("us.api.blizzard.com"),
        headers,
        Some(req_body.clone()),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Wrong issuer.
    let wrong = tavern_core::jwt::sign(
        &claims("https://oauth.invalid", 42, "commerce.entitlements.basic"),
        &keypair,
    )
    .unwrap();
    let mut headers = HeaderMap::new();
    headers.insert(
        header::AUTHORIZATION,
        format!("Bearer {wrong}").parse().unwrap(),
    );
    headers.insert(header::CONTENT_TYPE, "application/json".parse().unwrap());
    let app = tavern_account::router(state.clone());
    let resp = send(
        app,
        Method::POST,
        "/Client/EntitlementService/v1/GetOwnedLicenseIds",
        Some("us.api.blizzard.com"),
        headers,
        Some(req_body.clone()),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Missing scope.
    let unscoped =
        tavern_core::jwt::sign(&claims(&state.issuer_url, 42, "openid"), &keypair).unwrap();
    let mut headers = HeaderMap::new();
    headers.insert(
        header::AUTHORIZATION,
        format!("Bearer {unscoped}").parse().unwrap(),
    );
    headers.insert(header::CONTENT_TYPE, "application/json".parse().unwrap());
    let app = tavern_account::router(state.clone());
    let resp = send(
        app,
        Method::POST,
        "/Client/EntitlementService/v1/GetOwnedLicenseIds",
        Some("us.api.blizzard.com"),
        headers,
        Some(req_body.clone()),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // Valid token + empty candidate list.
    let valid = tavern_core::jwt::sign(
        &claims(&state.issuer_url, 42, "commerce.entitlements.basic"),
        &keypair,
    )
    .unwrap();
    let mut headers = HeaderMap::new();
    headers.insert(
        header::AUTHORIZATION,
        format!("Bearer {valid}").parse().unwrap(),
    );
    headers.insert(header::CONTENT_TYPE, "application/json".parse().unwrap());
    let app = tavern_account::router(state);
    let resp = send(
        app,
        Method::POST,
        "/Client/EntitlementService/v1/GetOwnedLicenseIds",
        Some("us.api.blizzard.com"),
        headers,
        Some(req_body),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let json: serde_json::Value = serde_json::from_slice(&body_bytes(resp).await).unwrap();
    assert_eq!(json["ownedLicenseIds"], serde_json::json!([]));
}
