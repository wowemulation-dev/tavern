# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Wire-format correction (M12): form-encoded login flow (`POST
  /login/{locale}/` + `POST /login/{locale}/password`), `{inputs:[...]}`
  SRP challenge format, csrf_token correlation, 302 redirects,
  `authentication-state`/`error-code` response headers, service ticket
  format `<REGION>-<32hex>-<accountId>`, authorization code format
  `<REGION>STP<40-uppercase-alnum>`, SSO cookies (`login.key`, `opt`),
  OAuth callback (`GET /callback/oauth2/code/account-settings`),
  `POST /api/` bootstrap, `POST /api/logout`
- Session infrastructure (M13): `SESSIONID` cookie (base64 UUID, 30-min
  TTL, HttpOnly), `XSRF-TOKEN` cookie + `X-XSRF-TOKEN` header double-submit
  CSRF, session-based `/api/*` auth replacing `X-Account-Id` header
- Phoenix client secret seeded via migration `0005` (SHA-256 hash)
- Battle.net-specific JWT claims: `client_roles`, `account_roles`,
  `authorities`, `programs`, `env`, `active`, `account_authorities`,
  `client_authorities`, `account_id`, `username` (27 claims total)
- Token format: `token_type: "bearer"` (lowercase), `expires_in: 86399`
- Signing key metadata sidecar (`keys/signing.pem.meta`): project,
  environment, kid, purpose, created, note. Server logs a warning at
  startup for demo/test keys
- Demo signing key at `keys/signing.pem` with default path `keys/signing.pem`
- `KeyMeta` type in `tavern-core` for loading and checking key metadata
- `oauth2c` validation for `client_credentials` and `token-exchange` grants
- Key metadata tests (51 total tests)

### Changed

- Updated README status to MVP complete, added running instructions and
  current grant types
- Filled in `docs/oauth-oidc-implementation.md` with implementation details
  (endpoints, grant types, tokens, claims, signing keys, error format)
- Updated `docs/plan.md`: M0-M13 marked complete, M12/M13 verification gates
  checked, Claims struct listing updated to 27 fields, M14-M15 marked pending
- Updated `docs/architecture.md` status to implemented
- Updated `docs/plan.md` to note M12 and M13 as done
- Updated CHANGELOG.md with M12-M13 entries and recent fixes

### Fixed

- `azp` and `aud` claims removed from access tokens per capture (present
  only in ID tokens)
- Userinfo returns 403 for M2M tokens per capture (was 401)
- Client credentials grant reads `client_id` from resolved Basic auth,
  not form body
- Token-exchange M2M path uses resolved `client_id` from Basic auth
