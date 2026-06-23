# Implementation Plan

> **Status:** Plan. Nothing here is implemented yet. Each milestone leaves the
> workspace building and tests passing.

This plan bootstraps Tavern in atomic, verifiable units. The first goal is a
working web-login and account-management experience backed by OAuth — the
`account.battle.net` and `oauth.battle.net` surfaces. Everything that connects
to game clients comes after the MVP.

## MVP Scope

**In scope** (the MVP ends at Milestone 10):

- `account.battle.net`: registration, SRP login, account management, logout.
- `oauth.battle.net`: discovery, authorize, token, userinfo, JWKS, revoke.

**Out of scope** (post-MVP, listed at the end):

- Game-client authentication (`bgs-auth`, the BGS `Logon` RPC).
- `device_code` grant, RFC 8693 token-exchange (DPLT), `client_sso` grant.
- Passkeys, 2FA, phone verification, captcha.
- Store, payments, transactions, wallet.

## Rules

- Every milestone must leave `cargo build --workspace`,
  `cargo clippy --workspace -- -D warnings`, and `cargo nextest run` green.
- Every `crypto` or `db` unit has tests. No logic in binaries.
- No `unwrap`/`expect` in non-test code without a justification comment.
- Milestones are sequential; dependencies are noted. Each is a checkpoint.

## Milestones

### Milestone 0 — Workspace skeleton

**Goal:** a compiling, lint-clean workspace with empty crates and binaries.

**Build:**

- Root `Cargo.toml` as `[workspace]` with shared `[workspace.dependencies]`
  (`axum`, `sqlx`, `tokio`, `thiserror`, `anyhow`, `askama`, `serde`,
  `tracing`, `jsonwebtoken`, `rand`).
- `crates/tavern-core`, `crates/tavern-db`, `crates/tavern-oauth`,
  `crates/tavern-account` as library crates.
- `bin/oauth-server`, `bin/account-server` as binary crates.
- SPDX header on every `.rs` file.

**Verify:**

- [ ] `cargo build --workspace` succeeds.
- [ ] `cargo clippy --workspace -- -D warnings` clean.
- [ ] `cargo nextest run` green (one trivial test per crate).

### Milestone 1 — `tavern-core`: config, errors, domain types

**Goal:** the pure foundation everything imports.

**Depends on:** Milestone 0.

**Build:**

- Error enum via `thiserror` (one variant per failure class).
- Config struct and loader from environment and an optional file
  (`DATABASE_URL`, `BIND_ADDR`, `ISSUER_URL`, signing-key path).
- Domain types as plain structs: `Account`, `Credential`, `OAuthClient`,
  `AuthorizationCode`, `RefreshToken`, `Session`, `ServiceTicket`.

**Verify:**

- [ ] Config parser accepts valid env and rejects missing `DATABASE_URL`.
- [ ] Error conversion tests pass.
- [ ] No I/O in the crate (no `tokio`, no `sqlx` dependency here).

### Milestone 2 — Postgres dev container and `tavern-db` pool

**Goal:** a reproducible Postgres 16 database and a working pool plus migration
runner.

**Depends on:** Milestone 1.

**Build:**

- `dev/Containerfile` based on `postgres:16`, plus a `podman` run wrapper.
- `tavern-db`: `PgPool` builder, `sqlx::migrate!` runner, admin auto-migrate
  flag.
- Migration `0001_init`: `accounts` and `credentials` tables.

**Verify:**

- [ ] `podman` brings up Postgres 16; `DATABASE_URL` connects.
- [ ] Migration applies; a row can be inserted and read via `psql`.
- [ ] `cargo sqlx prepare` generates the query cache.

### Milestone 3 — `tavern-db`: repositories

**Goal:** typed data access for accounts and credentials.

**Depends on:** Milestone 2.

**Build:**

- Repository modules: `accounts`, `credentials` (insert, find by email, find
  by id, update).
- Compile-time-checked queries via `sqlx::query!`.

**Verify:**

- [ ] Integration tests against the container: CRUD on accounts and credentials.
- [ ] `sqlx::query!` calls compile against the live schema.

### Milestone 4 — `tavern-core`: SRP6a

**Goal:** the credential math, pure and unit-tested.

**Depends on:** Milestone 1.

**Build:**

- SRP6a group parameters (2048-bit modulus, generator 2), salt generation,
  verifier computation.
- Server session: generate `public_B`, verify the client's `M1` proof.
- Pure functions only.

**Verify:**

- [ ] Known SRP6a test vectors pass.
- [ ] Property test: `register(pw)` then `login(pw)` succeeds; wrong password
      fails.

### Milestone 5 — `tavern-core`: JWT and JWKS signing

**Goal:** RS256 token signing and verification.

**Depends on:** Milestone 1.

**Approach:** this milestone wraps the `jsonwebtoken` crate (already a
workspace dependency); it does not reimplement RSA. Tavern builds a thin layer
over the library: load a keypair from PEM, sign RS256 tokens with our claims,
verify them, publish the public key as a JWK, and model key rotation
(active/retired).

**Build:**

- RSA keypair loading/generation via the crypto library, JWK encoding, RS256
  signing with our claim struct, signature verification.
- `signing_keys` concept (active and retired) over the library primitives.

**Verify:**

- [ ] Sign a token, decode it, verify the signature.
- [ ] JWKS round-trip: published JWK verifies a signed token.

### Milestone 6 — `tavern-db`: remaining schema and repos

**Goal:** the full data model and seeded known clients.

**Depends on:** Milestone 3.

**Build:**

- Migration `0002_oauth`: `oauth_clients`, `authorization_codes`,
  `refresh_tokens`, `sessions`, `service_tickets`, `signing_keys`,
  `account_licenses`.
- Repositories for each table.
- Seed the known `oauth_clients` observed in traffic (shop, account-settings,
  developer portal).

**Verify:**

- [ ] Migration applies on a clean database.
- [ ] Repository tests pass; seeded clients are queryable.

### Milestone 7 — `tavern-account`: registration and SRP login

**Goal:** a human can register and log in via the web.

**Depends on:** Milestones 4, 6.

**Build:**

- axum router: `GET /login/{locale}/`, `POST /login/srp` (challenge),
  `POST /login/{locale}/password` (verify proof, start session, issue service
  ticket).
- Registration: `POST /creation/flow/creation-full/step/*` computing the SRP
  verifier and creating the account.
- Session cookie and one-time service ticket issuance.

**Verify:**

- [ ] Integration test: register, fetch SRP challenge, compute the proof
      client-side in the test, submit, assert session cookie and `ST` issued.
- [ ] Wrong password is rejected; replayed service ticket is rejected.

### Milestone 8 — `tavern-oauth`: OIDC provider

**Goal:** the full OAuth round-trip works.

**Depends on:** Milestones 5, 6.

**Approach:** before writing these endpoints, spike `oxide-auth` in a
throwaway branch (decision recorded 2026-06-23). `oxide-auth` is the only
real Rust OAuth2 authorization-server library, but it supports only the
authorization-code grant, the canonical repo is gone, and its standard-flow
assumptions fight Tavern's SRP→service-ticket→authorize bridge. The spike
settles hand-written (A) versus build-on-oxide-auth (B); the default is
hand-written endpoints over the `jsonwebtoken` wrapper, because the endpoints
are thin and tightly coupled to the SRP login flow.

**Build:**

- `GET /.well-known/openid-configuration`, `GET /jwks/certs`.
- `GET /authorize` (consume `ST` from query, validate client and redirect,
  mint an authorization code, redirect to callback).
- `POST /token` (`authorization_code` and `refresh_token` grants; JWT access,
  opaque refresh, ID token).
- `GET /userinfo`, `POST /revoke`, `POST /v2/check_token`.

**Verify:**

- [ ] Integration test: authorize with a service ticket, exchange the code for
      tokens, decode and assert the access-token JWT claims, call userinfo.
- [ ] Refresh-token grant rotates and revokes.

### Milestone 9 — `tavern-account`: management API and UI

**Goal:** the account management experience, server-rendered.

**Depends on:** Milestone 7.

**Build:**

- `/api/*` endpoints: `user`, `details`, `security`, `privacy`, `overview`,
  `games-and-subs`, `env`, `location/country-list`.
- `askama` templates: login page, registration flow, dashboard, security
  (password change).
- Password change: re-verify the old password, rewrite the SRP verifier.

**Verify:**

- [ ] End-to-end HTTP test: register through the flow, log in, view the
      dashboard, change the password, log in with the new password.

### Milestone 10 — Binaries and end-to-end

**Goal:** two runnable servers and a full cross-service flow. **MVP complete.**

**Depends on:** Milestones 8, 9.

**Build:**

- `oauth-server` and `account-server` binaries: load config, build the pool,
  mount the router, bind, expose `/health` and `/ready`.
- Cross-service end-to-end flow wiring.

**Verify:**

- [ ] `cargo run` both servers; a scripted browser flow goes from authorize to
      account login and back to a valid token.
- [ ] `cargo clippy --workspace -- -D warnings` and `cargo nextest run` green
      across the workspace.

## Post-MVP (Connecting to Clients)

Deferred, in rough priority order:

- `bgs-auth`: `bgs.protocol.authentication.v1.AuthenticationService.Logon` over
  BGS v1 WSS; `session_key` issuance and the realm-server key-sharing question.
- RFC 8693 token-exchange (DPLT) and `client_sso` grant for the desktop app.
- `device_code` grant (RFC 8628).
- Passkeys, 2FA / authenticator, phone verification, captcha.
- Store, payment, transaction, and wallet surfaces (stubbed in the MVP).
