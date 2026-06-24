# Implementation Plan

> **Status:** Plan. Nothing here is implemented yet. Each milestone leaves the
> workspace building and tests passing.

This plan bootstraps Tavern in atomic, verifiable units. Every game-client
line logs in over the same `/bnetserver/login/` path with a `LoginForm`
envelope, differing only in the password proof; the desktop app logs in via
OAuth token-exchange. All paths converge on one shared account/ticket backend
(see `docs/architecture.md`):

- **1.13.x, 1.14.x Vanilla**: `/bnetserver/login/` + `LoginForm`, plaintext
  (`sha_pass_hash`). (1.13.x's exact path is unconfirmed; assumed to match
  1.14.x until a 1.13.x fork is available.)
- **2.5.x TBC, 3.4.x WotLK, 4.4.x Cata**: `/bnetserver/login/` +
  `/bnetserver/login/srp/` + `LoginForm`, BnetSRP6v2 (M4).
- **Battle.net desktop app**: `/token` RFC 8693 token-exchange.

The legacy 256-bit realm SRP6 (retail 2.4.3/3.3.5a) is out of scope.

## MVP Scope

**In scope** (the MVP ends at Milestone 11):

- Game-client bnet login for all advertised lines, plus the browser web login.
- Account registration, management API, and SSR UI.
- The OIDC provider (discovery, authorize, token, userinfo, JWKS, revoke),
  including the desktop-app RFC 8693 token-exchange grant.

**Out of scope** (post-MVP, listed at the end):

- BGS v1 WSS transport (`bgs-auth`, the `Logon` RPC).
- `device_code` grant (RFC 8628), `client_sso` grant.
- Passkeys, 2FA / authenticator, phone verification, captcha.
- Store, payments, transactions, wallet.

## Rules

- Every milestone must leave `cargo build --workspace`,
  `cargo clippy --workspace -- -D warnings`, and `cargo nextest run` green.
- Every `crypto` or `db` unit has tests. No logic in binaries.
- No `unwrap`/`expect` in non-test code without a justification comment.
- Milestones are sequential; dependencies are noted. Each is a checkpoint.
- The OAuth/OIDC provider must be validated with `oauth2c` (installed via
  `mise`) against RFC-compliant flows once the servers are runnable (M11).
  This is a mandatory verification gate: `oauth2c` sends real form-encoded
  requests, exercises PKCE, and discovers endpoints from OIDC metadata, so it
  catches interop gaps the integration tests might miss.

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

### Milestone 7 — `tavern-account`: registration and the shared ticket-mint backend

**Goal:** account registration plus the shared login-ticket backend that every
generation's transport delegates to.

**Depends on:** Milestones 4, 6.

**Build:**

- Registration: create the account and a game-account record. Store
  credentials in **both** schemes so any client line can log in: a BnetSRP6v2
  verifier (M4) for the 2.5+/3.4/4.4 lines, and a `sha_pass_hash`
  (`SHA256(hex(SHA256(name)) + ":" + UPPER(password))`) for the Vanilla
  plaintext line.
- The shared `mint_login_ticket(account_id)` module, returning an opaque ticket
  stored via the `service_tickets` repository (M6). All transports call this.
- Browser web login as the first transport: `GET /login/{locale}/`,
  `POST /login/srp` (challenge), `POST /login/{locale}/password` (verify proof,
  mint a ticket, start a session), `GET /login/ticket-login`. Routed by path
  regardless of host prefix (single-host deployment at `account.wowemu.dev`).

**Verify:**

- [ ] Integration test: register, fetch the SRP challenge, compute the proof
      client-side in the test, submit, assert a session and a one-time ticket.
- [ ] Wrong password is rejected; a replayed ticket is rejected.

### Milestone 8 — `tavern-account`: game-client bnet login

**Goal:** real game clients can log in over `/bnetserver/login/`.

**Depends on:** Milestone 7.

**Build:**

- `POST /bnetserver/login/` (GET + POST) with the `LoginForm` envelope
  (`inputs`: `account_name`, and either `password` or `public_A` +
  `client_evidence_M1`).
- Password-proof branch, selected by the stored credential scheme:
  - Vanilla (plaintext): verify `sha_pass_hash` =
    `SHA256(hex(SHA256(name)) + ":" + UPPER(password))`.
  - TBC/WotLK/Cata (BnetSRP6v2): `POST /bnetserver/login/srp/` issues the SRP
    challenge; the client returns `public_A` + `client_evidence_M1`; verify via
    M4.
- On success, mint a login ticket via the shared backend. Companion paths
  `/bnetserver/refreshLoginTicket/`, `/bnetserver/gameAccounts/`,
  `/bnetserver/authenticator/?token=`.
- The `LoginForm` protobuf codec (vendored from the management proto set).

**Verify:**

- [ ] SRP-line integration test: challenge, compute `public_A` + `M1`, submit,
      assert a login ticket is issued and the client's computed session key
      matches.
- [ ] Plaintext-line integration test: submit `account_name` + `password`,
      assert a login ticket is issued.
- [ ] Wrong password is rejected for both proof schemes.

### Milestone 9 — `tavern-oauth`: OIDC provider (desktop-app transport)

**Goal:** the full OAuth round-trip works, including the desktop-app grant.

**Depends on:** Milestones 5, 6, 7.

**Approach:** hand-written endpoints over the `jsonwebtoken` wrapper (M5). An
`oxide-auth` spike (decision 2026-06-23) confirmed hand-written is the lower-
risk path; the desktop-app token-exchange grant is non-standard and not
covered by any library anyway.

**Build:**

- `GET /.well-known/openid-configuration`, `GET /jwks/certs`.
- `GET /authorize` (consume the login ticket from query, validate client and
  redirect, mint an authorization code, redirect to callback).
- `POST /token` with `authorization_code` and `refresh_token` grants (JWT
  access, opaque rotatable refresh, ID token), plus the desktop-app
  `urn:ietf:params:oauth:grant-type:token-exchange` grant exchanging a BGS JWT
  for a DPLT.
- `GET /userinfo`, `POST /revoke`, `POST /v2/check_token`.
- Issuer is `https://oauth.wowemu.dev` (the deployment host); the discovery
  document and `iss` claim use it.

**Verify:**

- [ ] Integration test: authorize with a login ticket, exchange the code for
      tokens, decode and assert the access-token JWT claims, call userinfo.
- [ ] Refresh-token grant rotates and revokes.
- [ ] Desktop-app token-exchange test: a BGS JWT exchanges for a DPLT.

### Milestone 10 — `tavern-account`: management API and UI

**Goal:** the account management experience, server-rendered.

**Depends on** Milestone 7.

**Build:**

- `/api/*` endpoints, the complete captured surface grouped by concern:
  - Account: `user`, `details`, `details/address` (GET + PUT),
    `details/battletag/rules`.
  - Security and privacy: `security`, `privacy`, `privacy/profile`, `passkeys`,
    `approvals`, `account-connections`.
  - Games and entitlements: `overview`, `games-and-subs`, `classic-games`,
    `game-account/creation/rules`, `time-gated-games`.
  - Locale and region: `env`, `location/url`, `location/country-list`,
    `location/country-address-metadata`.
  - Communications: `communication-preferences`.
  - Commerce (return empty/stubbed): `transactions`, `wallet`, `external-subs`,
    `vc/lastUsed`, `vc/ecosystem`.
- `askama` templates: login page, registration flow, dashboard, security
  (password change).
- Password change: re-verify the old password, rewrite both the SRP verifier
  and the `sha_pass_hash`.

**Verify:**

- [ ] End-to-end HTTP test: register through the flow, log in, view the
      dashboard, change the password, log in with the new password.

### Milestone 11 — Binaries and end-to-end

**Goal:** two runnable servers and a full cross-generation flow. **MVP complete.**

**Depends on:** Milestones 9, 10.

**Build:**

- `oauth-server` and `account-server` binaries: load config, build the pool,
  mount the router, bind, expose `/health` and `/ready`.
- Cross-service end-to-end flow wiring.

**Verify:**

- [ ] `cargo run` both servers; a scripted flow exercises the SRP-line
      bnet login, the browser web login, and the desktop-app OAuth round-trip
      end to end.
- [ ] `oauth2c` validation: run `oauth2c [issuer-url]` against the running
      `oauth-server` for the authorization_code grant (with PKCE), the
      client_credentials grant, and the token-exchange grant. All must succeed
      with real form-encoded requests and browser-driven flows. This is a
      **mandatory** gate per the Rules section.
- [ ] `cargo clippy --workspace -- -D warnings` and `cargo nextest run` green
      across the workspace.

## Browser flow milestones

Three wiring milestones close the gaps identified in the M11 assessment so the
browser experience works end-to-end.

### Milestone 12 — Browser login flow: session cookie + redirect chain

**Goal:** a human can log in via the browser and reach the OAuth authorize
flow.

**Depends:** Milestone 11.

**Build:**

- After SRP login proof is verified (`POST /login/{locale}/password`), set an
  `HttpOnly; Secure; SameSite=Lax` session cookie (`SESSIONID`) backed by the
  `sessions` table (M6). Replace the `X-Account-Id` header mechanism in the
  `/api/*` and `/overview` handlers with cookie-based session resolution.
- After login, redirect to the OAuth authorize endpoint with the login ticket
  as a query parameter: `oauth/authorize?st=...`. The redirect target comes
  from the `ref` query parameter on the original `/login/{locale}/` request.
- Add a `GET /login/{locale}/` handler that preserves the `ref` parameter so
  the redirect chain can complete.
- Logout: `GET /logout` clears the session cookie and deletes the session row.

**Verify:**

- [ ] Integration test: POST `/login/srp` → POST `/login/{locale}/password`
      → assert `Set-Cookie: SESSIONID=...` and a 302 redirect to
      `oauth/authorize?st=...`.
- [ ] Cookie-authenticated request to `/api/user` returns account data without
      an `X-Account-Id` header.
- [ ] `/logout` clears the cookie and subsequent requests are unauthenticated.

### Milestone 13 — Browser-side SRP computation

**Goal:** the login page computes the SRP proof client-side so the password
never leaves the browser.

**Depends:** Milestone 12.

**Build:**

- A minimal JavaScript module (served as a static asset or inlined in the
  login template) that implements the client side of BnetSRP6v2: reads the
  challenge from `/login/srp`, computes `publicA` and `clientEvidenceM1` from
  the password using the challenge parameters (PBKDF2-HMAC-SHA-512, SHA-256
  padded-pair hashing), and submits the proof to `/login/{locale}/password`.
  This mirrors the real `srp-client.js` / `srp6a-routines.worker.js`.
- The login page (`login.html` template) is updated to use this module instead
  of the current placeholder message.

**Verify:**

- [ ] Manual browser test: open `/login/en/`, enter email + password, assert
      a redirect to the OAuth callback with a `code` parameter.
- [ ] The password field is never sent to the server (verify in browser DevTools
      network tab — only `publicA` and `clientEvidenceM1` appear in the proof
      POST).
- [ ] Wrong password is rejected and an error is shown on the login page.

### Milestone 14 — Account creation flow and OAuth authorize → callback

**Goal:** new accounts can be created via the multi-step browser flow, a
welcome email is sent, and the full browser-driven OAuth authorization_code
flow completes with `oauth2c`.

**Depends:** Milestone 13.

**Build:**

The creation flow mirrors the real `account.battle.net` multi-step wizard,
verified against the captured `account-creation-flow-network-2026-05-29.har`
trace. Each step is a `POST /creation/flow/creation-full/step/<step>` with
`_csrf`, session state in cookies, and a `flow-resume-context` cookie
carrying the original OAuth callback URL.

The observed step order from the capture (not the spec's logical table):

- **`POST /creation/flow/creation-full/step/{step}`** for the steps in the
  order the capture shows them:
  1. `get-started` — `_csrf`, `country`, `dob-year`, `dob-month`, `dob-day`.
     (Not in this capture — likely completed before tracing began; documented
     in the spec's step table.)
  2. `provide-name` — `_csrf`, `firstName`, `lastName`.
  3. `provide-credentials` — `_csrf`, `email`, `phone-number` (optional).
  4. `sms-captcha-gate` — `_csrf`, Arkose captcha token. Returns **302**
     (redirects to the Arkose challenge widget, then back). Stubbed: accepted,
     no actual captcha verification.
  5. `phone-number-verification` — `_csrf`, `sms-verification-code` (6-digit).
     Stubbed: accepted, no SMS sent.
  6. `legal-and-opt-ins` — `_csrf`, `tou-agreements-implicit`
     (ToS UUID;version), `opt-in-blizzard-news-special-offers` (true/false).
  7. `set-password` — `_csrf`, `password`. **Account is created on this
     step**: call `registration::register()` to store both credential schemes
     (M7) and create the default game account.
  8. `set-battletag` — `_csrf`, `battletag`. Returns **200** (the SPA
     navigates client-side after; no 302 redirect in the capture).
- **`GET /creation/flow/creation-full`** — the creation SPA / wizard page.
  `GET /creation/flow/creation-full/back` — navigate back one step (observed
  between `provide-credentials` and `sms-captcha-gate`).
- **`GET /creation/api/battletag-suggestion`** — generates a random BattleTag
  suggestion (the capture shows 20 calls as the user browsed suggestions).
- **Flow state cookies:** `flow-resume-context` (carries `callback-url`,
  `actor`, `app`, `continuation-type=RETURN_TO_REFERRER`, `flowTrackingId`,
  `accountIdentifier`), `SESSION`, `AccountManagement-State`
  (= `ACCOUNT_CREATION`), `XSRF-TOKEN`, `SESSIONID`. After the final step,
  the SPA follows the `callback-url` to the OAuth authorize endpoint with a
  login ticket.
- **Welcome email** (from the oauth-oidc spec, not the network capture):
  sent after account creation with an email-verification link
  (`/overview?ticket=<encrypted>`). Email language determined by GeoIP region.
  Requires SMTP config (`SMTP_HOST`, `SMTP_PORT`, `SMTP_FROM`) and a `lettre`
  dependency. Visiting the verification link sets `email_verified = true`.
- **`GET /authorize` redirect:** when the authorize endpoint receives a
  request without a valid `st` (login ticket), it redirects to
  `account/login/{locale}/?ref=<full-authorize-url>` so the flow continues
  after login or registration.
- **Registration page** (`register.html` template) linked from the login page.

**Verify:**

- [ ] `oauth2c` authorization_code + PKCE flow end-to-end: the browser opens,
      logs in (or registers through the multi-step flow), the callback receives
      a code, and the token exchange succeeds. This is the **mandatory oauth2c
      gate** from the plan Rules section.
- [ ] Integration test: POST through the full step sequence, assert account
      created with both credential schemes and a game account.
- [ ] Duplicate email at `provide-credentials` is rejected.
- [ ] Welcome email is sent with a verification link; visiting it marks
      `email_verified = true`.
- [ ] After the final step, the flow redirects to the original OAuth
      `callback-url` with a login ticket.

## Post-MVP

### Deferred

Deferred, in rough priority order:

- `bgs-auth`: BGS v1 WSS `AuthenticationService.Logon`, `session_key`
  issuance, and the realm-server key-sharing question.
- `device_code` grant (RFC 8628) and `client_sso` grant.
- Passkeys, 2FA / authenticator, phone verification, captcha.
- Store, payment, transaction, and wallet surfaces (stubbed in the MVP).
