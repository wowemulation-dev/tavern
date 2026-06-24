# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- OAuth / OIDC implementation documentation (`docs/oauth-oidc-implementation.md`)
- Protocol overview document (`docs/protocol-overview.md`)
- Architecture document (`docs/architecture.md`)
- Implementation plan (`docs/plan.md`)
- Cargo workspace skeleton: `tavern-core`, `tavern-db`, `tavern-oauth`, and
  `tavern-account` library crates, plus `oauth-server` and `account-server`
  binaries
- `tavern-core` configuration, error type, and domain entities (`Account`,
  `Credential`, `OAuthClient`, `AuthorizationCode`, `RefreshToken`,
  `Session`, `ServiceTicket`)
- `tavern-db` Postgres pool (`connect`) and embedded migration runner
  (`run_migrations`), with the `0001_init` migration (`accounts`,
  `credentials`)
- `tavern-db` repositories for `accounts` and `credentials` with
  compile-time-checked `sqlx::query!` macros and a committed `.sqlx/` offline
  query cache
- `tavern-db` migration `0002_oauth` (7 tables: `oauth_clients`,
  `authorization_codes`, `refresh_tokens`, `sessions`, `service_tickets`,
  `signing_keys`, `account_licenses`) and `0003_seed_oauth_clients`
- `tavern-db` repositories for `oauth_clients`, `authorization_codes`,
  `refresh_tokens`, `sessions`, and `service_tickets`
- `tavern-account` registration, ticket-mint backend, and browser SRP login
  (`POST /login/srp`, `POST /login/{locale}/password`): dual-credential
  storage (BnetSRP6v2 verifier + plaintext `sha_pass_hash`), `mint_login_ticket`,
  and the shared `client_proof` API in `tavern-core`
- Migration `0004`: `game_accounts` table and `sha_pass_hash` column on
  `credentials`
- `tavern-account` game-client bnet login (M8): `GET /bnetserver/login/`,
  `POST /bnetserver/login/srp/` (SRP challenge), `POST /bnetserver/login/`
  (dual proof verification — BnetSRP6v2 or plaintext), `POST
  /bnetserver/gameAccounts/`, `POST /bnetserver/refreshLoginTicket/`, with
  the `LoginForm` JSON envelope matching the TrinityCore proto-to-JSON wire
  format
- `tavern-oauth` OIDC provider (M9): discovery, authorize, token
  (authorization_code with PKCE, refresh_token, client_credentials, RFC 8693
  token-exchange), userinfo, JWKS, revocation, introspection. RFC 6749
  form-encoded, RFC 7636 PKCE, RFC 6749 §5.2 error format
- `tavern-account` management API and SSR UI (M10): complete `/api/*` surface,
  password change (rewrites both credential schemes), `askama` login page and
  dashboard templates
- Runnable binaries (M11): `account-server` and `oauth-server` with config
  loading, Postgres pool, migration runner, health/ready endpoints, and
  server bootstrapping. Validated with `oauth2c` against the
  `client_credentials` grant
- Battle.net web-login SRP6a (`BnetSRP6v2<SHA256>`) in `tavern-core`:
  group parameters, PBKDF2-HMAC-SHA-512 key derivation, verifier computation,
  and a single-use `ServerSession`. Verified against an independent Python
  oracle and matching the TrinityCore reference algorithm
- SRP design note (`docs/srp.md`) and golden-vector oracle (`dev/srp_oracle.py`)
- RS256 JWT signing and JWKS publishing in `tavern-core` (`jwt` module): a
  thin wrapper over `jsonwebtoken` and `rsa`, with `Claims`, `Keypair`, and a
  rotating `SigningKeys` set
- Dev Postgres 16 container (`dev/Containerfile`) and a `podman` control
  wrapper (`dev/db.sh`) for local development
- Discord, license, and status badges in README
- "What It Provides", "How It Works", and "For Developers" sections to README

### Changed

- Renamed `LICENSE` to `LICENSE.md`
- Rewrote README: clarified preservation scope, restructured goals and tech
  stack sections, updated license description

### Removed

### Fixed

- README status badge image

### Security
