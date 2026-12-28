# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2026-12-28] — Queued RestoreSession Completion (PLAN §B)

### Fixed

- A desktop `RestoreSession` at login capacity now completes. It was
  enqueued on the logon queue and notified through the
  `AuthenticationListener` logon-queue frames, but nothing ever finished
  it: the dequeue path only sent a queue-end frame, so the session never
  authenticated. REA evidence (bna 2.50.6 Windows `battle.net.dll`):
  `BattleNetSessions::RegisterServices` registers session-queue lambdas
  on `SessionListener` (`0xBCA72135` methods 5/6), separate from the
  logon queue. Queued restores are now notified via
  `SessionQueueUpdatedNotification`/`SessionQueueEndNotification` and
  complete on dequeue with the deferred `RestoreSessionResponse` plus
  `OnSessionCreated`; the session is validated before enqueueing, and no
  empty premature response is sent.
- The queue ticker pushes session-queue updates for session-queue
  entries instead of logon-queue frames.

### Changed

- `QueueEntry` loses the dead `sso_id` field (a misnamed vestige:
  `sso_id`/`sso_secret` are v1 `LogonResult` realm-join credentials,
  fields 11/12 — the restore credential is `session_key`,
  `RestoreSessionRequest` field 2). `on_logon_complete` generalizes to
  `completion_frames` plus a `session_queue` kind flag; logon accounting
  is unchanged (restores never consume a login slot).

## [2026-12-28] — Full BGS Service Coverage (PLAN §E)

### Added

- BGS service coverage expanded to **50 services**: the four binary-only
  services REA found in the bna clients — ClubService `0xE273DE0E` (56
  methods), ClubListener `0x80909D73` (21), legacy notification
  NotificationService `0x0CBE3C43` (4), and NotificationListener
  `0xE1CB2EA8` (1) — now have constants, method-id tables, dispatch arms,
  and handlers.
- ClubService/ClubListener in-memory backend: clubs, streams, messages,
  members, roles, states, invitations, suggestions, tickets, bans, and
  settings; 53/56 proven bindings implemented (50 Windows + 3 macOS
  getters) and 19/21 ClubListener pushes emitted.
- Legacy notification v1: `SendNotification` relay and
  `OnNotificationReceived` push on `0xE1CB2EA8`/`0x80000001`.
- Game-client social services with in-memory state and listener pushes:
  Presence v1/v2, Friends v1/v2, Whisper v2, Notification v2, BlockList
  v1, Report v1/v2-legacy/v3, UserManager v1, RecentPlayers v1,
  ClubMembership, and Channel v2 + membership.
- Desktop service parity: SessionService + SessionListener on the bna
  2.50.6 schemas; Diag, Voice, SocialNetwork, and Publication handlers
  (provider-less surfaces return empty state).
- Remote tool endpoints: Nydus web API paths, telemetry `/data` +
  `/collect`, entitlement `GetOwnedLicenseIds`, GeoIP headers, and CN-host
  routing.
- `bgs.proto` grown to 779 messages — 779/779 descriptor-exact and
  covering 650/650 client BGS message names.
- `dev/verify_bgs_protos.py` gates: message coverage, service dispatch
  (50/50), realm tuples (32 builds), and per-build service inventory.

### Changed

- Presence `BatchSubscribe` now returns initial state: v2 rides the stored
  `PresenceFieldState` entries in one `OnPresenceStateUpdated` frame
  (accounts with no fields are omitted); v1 returns one `OnSubscribe`
  snapshot covering every requested entity.
- Friends v1/v2 share one social graph: friendship adds/removes mirror
  across both per-dialect views, and attribute updates convert between v1
  `Variant` and v2 `VariantV2`.
- The four binary-only services moved from known-not-implemented to
  implemented; the verifier now reports 50/50 services dispatched.

### Fixed

- Unproven method bindings (ClubService AddMember/GetInvitation/
  SetMessagePinned; legacy notification Subscribe/Unsubscribe/Publish) are
  ignored with a warning instead of returning fabricated replies; negative
  tests assert they produce no frames.
- G0 (1.13.2) social RPCs are documented as world-connection-only (opcode
  `0x36f4`) and out of BGS-server scope; their package-qualified hashes are
  pinned in a test so they cannot alias the BGS hashes.

## [2026-12-26] — Synthetic v2 Load-Test Client (PLAN §D1)

### Added

- `bgs-client.py` v2 flows, all live-verified against the local stack:
  `v2logon` (LogonRequestV2 → OnExternalChallenge → mirrored web-login
  leg with LEGAL/AUTHENTICATOR/DONE handling → VerifyAuthToken →
  OnLogonComplete, then the v2 AccountService queries 101/108/201),
  `v2full` (GenerateAuthToken + cached-token re-logon on a second
  connection), `desktop` (CreateSession/DestroySession with the
  `OnSessionCreated`/`OnSessionDestroyed` pushes), and `desktoprestore`
  (RestoreSession with the key issued in `OnSessionCreated`).
- `bgs_pb2.py` regenerated from the current proto; `uv.lock` protobuf
  runtime 7.35.1 → 7.37.1 (protoc 37.1 gencode requires it).

### Changed

- The v1 `restore` flow is dropped: it sent a `SessionId` body to the
  dead `0x7E9859A3` hash and no v1 client has a session service. Session
  restore is a desktop operation; `desktoprestore` exercises the real
  bna 2.50.6 shape instead. The `character` flow now runs its realm
  commands on the authenticated connection (as the real 1.13.2 client
  does) instead of a post-restore reconnect.
- The v2 collect loops abort on a non-zero response status instead of
  waiting 30s for a push the failure path never sends.

### Fixed

- `complete_authentication` now loads the account battle tag: the
  LogonRecord, both AccountInfo responses, and the persisted
  `bgs_sessions` row all read `session.battle_tag`, and only the restore
  path set it — fresh logons carried an empty battle tag everywhere.
- `complete_authentication` now persists the v2 restorable session row.
  The `bgs_sessions` insert lived only in the v1 GenerateSSOToken path,
  so `find_valid_by_session_key` had nothing to find and desktop restore
  always failed with "invalid or expired session key".

## [2026-12-26] — v1 AccountService 45/46 and Wrapper Fixes (PLAN §C1-§C3)

### Added

- v1 `GetAccountInfo` (45, 1.14.4+) populated from the account row
  (battle tag, email, phone, full name, birthdate, country, preferred
  region, email-verified); unsourced fields stay unset.
- v1 `GetAccountPlatformRestrictions` (46, 1.14.4+) as a valid empty
  response — Tavern models no squelch or legal-country restrictions;
  whether the client treats unset as "none" is a capture question.
- v1 `IsIgrAddress` (15, 1.13.2-1.14.3) returning NoData per the
  descriptor; `GetCAISInfo` (35), `GetAuthorizedData` (37), and
  `GetSignedAccountState` (44) as explicit typed empty responses instead
  of the NoData fallthrough comment. 37/44 reuse the field-identical v2
  messages.
- Resources (`0xECBE75BA`) dispatch: `GetTitleIcons` (2, 1.14.4+ —
  verified absent from 1.13.2/1.14.3) returns an empty title-icon list;
  `TitleIconContentHandle`/`GetTitleIconsRequest`/`GetTitleIconsResponse`
  modeled. `GetContentHandle` keeps the not-implemented behavior.
- `docs/bgs-protocol-versions.md`: the 1.14.4+ auth-method removals are
  benign — handler arms simply never fire; session restore moves to
  VerifyWebCredentials (7)/GenerateWebCredentials (8). Re-verified
  against the 1.15.8/3.4.3/5.5.3 descriptors.
- Four unit tests: both wrapper wire shapes, the v1-vs-v2 `AccountInfo`
  field-1 discriminator, and the Resources empty response (112 total).

### Changed

- `GetGameTimeRemainingInfoResponse` wraps `GameTimeRemainingInfo` at
  field 1 (1.13.2 and 1.14.4 agree); the pre-C1 top-level scalars
  matched no descriptor.
- `GetGameSessionInfoResponse` carries `session_info` at field 2 with the
  real `GameSessionInfo` shape (1.13.2 fields 3-9; 1.14.4 adds
  `platform_id`/`igr_paid`); the fabricated `session_count = 1` and the
  bare-message body are gone. `GameSessionLocation`/`IgrId` modeled;
  deprecated fields skipped with comments.
- v1/v2 message name collisions resolved by the established convention
  (v2 gets the suffix): `AccountInfoV2`, `GetAccountInfoResponseV2`,
  `GetAccountInfoRequestV2`, `CAISV2`; the v1 `AccountInfo`/`CAIS` take
  the plain names.

## [2026-12-26] — Desktop SessionService v2 (PLAN §B1/§B2)

### Added

- bna 2.50.6 session schemas in `bgs.proto`: `Identity`, `CreateOptions`,
  `RestoreOptions`, `StateOptions`, `SessionKey`, `SessionState` with
  `BillingState`/`BenefactorState`/`BenefactorId`/`SessionConstraint`,
  and the five `SessionListener` notifications. Method ids 4
  (`GetSignedSessionState`), 5 (`GetSessionState`), and 6
  (`MarkSessionAlive`) plus the `session_listener` module (1, 2, 4, 5,
  6 — there is no method 3).
- `OnSessionCreated` push after `CreateSession`/`RestoreSession` and
  `OnSessionDestroyed` after `DestroySession` on hash `0xBCA72135`; the
  pushes ride the response path like `OnLogonComplete`.
- `bgs_sessions::find_valid_by_session_key` (+ regenerated `.sqlx`
  offline cache): the desktop `RestoreSessionRequest` carries no SSO id,
  so the session key issued in `OnSessionCreated` is the restore
  credential (Tavern policy — the descriptor proves the shape, not the
  client behavior).
- Four unit tests: listener frame target, restore-request shape, destroy
  NoData + push, create issue + push (108 total).

### Changed

- Session proto replaced, not patched: the tavern-invented
  `SessionOptions`/`UpdateSessionRequest` and the
  `keep_alive_interval`/`idle_timeout` variables matched no descriptor
  and are deleted. `SessionId.game_account` is now the v2 varint
  `GameAccountHandleV2`; `SessionVariables` uses the descriptor's
  `creation_timeout_s`/`recommended_mark_alive_interval_s`/
  `max_mark_alive_interval_s` (Tavern policy values 30/60/120 s).
- `DestroySession` returns a `NoData` response frame (previously an
  empty frame list — the client would hang waiting for a reply).
- `RestoreSession` decodes the real request; missing or invalid session
  keys get a status-1 response instead of silence.
- `GetSignedSessionStateResponse.signed_token` left unset — same REA
  principle as the account-side signed state.
- `SESSION_LISTENER_V2` moved out of the "known v1 service (not
  implemented)" dispatch arm; it is a v2 hash.

### Verified

- Migration 0027 (v2 token kinds) applied against a live Postgres 16
  (podman): `kind` CHECK constraint and nullable `account_id`/
  `session_id` present; seed accounts load. First live validation of
  the migration.

## [2026-12-26] — v2 AccountService Completion (PLAN §A4)

### Added

- v2 AccountService handlers for methods 99 (`GetAuthorizedData`,
  1.60.1.70245+ only), 103 (`GetOptIns`), 104 (`GetRestriction`), 105
  (`GetSecurityStatus`), 106 (`GetCAIS`), 107 (`GetParentalControl`),
  and 108 (`GetGameAccountLinks`), with proto messages verified against
  the per-build descriptors (1.15.9.69722 and 1.60.1.70245) and method
  ids re-verified against the descriptor service block.
- `GetAccountInfo` populates `AccountInfo` from the account row: email,
  country (alpha-3), home/preferred/legal region, legal locale,
  birthdate, phone, and full name. Fields with no source
  (`default_currency`, `ratings_board_minimum_age`, `flags`) stay unset;
  descriptor field 15 (`age_verification`) is not modeled.
- Wire test pinning the `VariantV2` oneof encoding to the descriptor
  field numbers (bool = 1, uint = 6, blob = 5).

### Changed

- `VariantV2` is now a real `oneof type` matching the client's
  `bgs.protocol.v2.Variant`; the generated API can no longer express a
  multi-field value. The v1 `Variant` stays a flat optional set (its
  1.13.2 descriptor shape).
- `GetSignedAccountStateResponse.token` is left unset instead of
  carrying `battle_tag`. Nothing proves the client validates a signed
  state token, and bgs-server holds no signing key; the REA/capture
  question is recorded in PLAN §A4.
- The v2 security-status message is named `SecurityStatusV2` to avoid
  colliding with the v1 1.14.0+ `AccountState.security_status` message,
  which has different field numbers.
- Responses with no Tavern data source (opt-ins, restrictions, CAIS,
  parental controls) return valid empty bodies; `GetSecurityStatus`
  stays unset rather than guessing `false` for a 2FA account.

### Fixed

- Unresolved `TlsStream` intra-doc link in account-server (doc gate is
  warning-free again).

## [2026-12-26] — v2 Auth Token Model (PLAN §A1/§A2)

### Added

- Migration `0027`: `v2_auth_tokens` splits into two kinds. `challenge`
  tokens are session-bound at mint, account-unassigned until the web
  login binds them, single-use with a 5-minute TTL refreshed at bind.
  `cached` tokens are 30-day, revocable, account-bound, multi-use.
  `account_id` becomes nullable (a challenge token exists before the web
  login names its account).
- Cached-token logon: `handle_logon` reads `LogonOptions.auth_token`; a
  valid cached token completes authentication without an external
  challenge (NoData response + `OnLogonComplete` push). Invalid,
  revoked, or expired tokens fall through to the challenge flow.
- `tavern_db::v2_auth_tokens`: `mint_challenge`, `mint_cached`,
  `validate_cached`, `revoke`, `revoke_account` (the revoke functions
  have no caller yet — wiring into password change et al. is open work).
- The authenticator login gate carries the v2 token:
  `pending_authenticators` stores `(account_id, Option<token>)` and
  `post_client_authenticator` binds it at DONE (PLAN §A2).

### Changed

- `GenerateAuthToken` rejects unauthenticated callers and mints a
  persisted 32-byte cached token for the authenticated account instead
  of an ephemeral random string (the old comment misread the method as
  a URL-refresh helper; the bna model is post-logon cached-token issue).
- `VerifyAuthToken` consumes with a session check: a challenge token
  minted for another session is rejected. Legacy rows with no session
  binding stay consumable until the capture settles the real flow.
- Challenge tokens are persisted at mint (`mint_challenge`) so the
  session binding survives process restarts.

## [2026-12-26] — Live-Install Realm Tuples (PLAN §A6)

### Changed

- `realm_version` covers the three remaining live installs in the
  wine prefix, version strings read from the binaries: 1.15.9.71313
  (Classic Era, v2), 2.5.6.71321 (BC Anniversary, v2 — new 2.5.6 minor;
  its descriptors carry the v2 service set),
  5.5.4.71317 (MoP Classic, v2). All four live installs now hit exact
  tuples (32 builds). The `wow-patcher` repo's stale Forever record was
  refreshed separately (71427 → 71619).

## [2026-12-26] — Forever Pin Reconciliation (PLAN §A6)

### Changed

- Confirmed the pinned Forever target: the live `_forever_` install reports
  1.60.1.71619 (version string read from `Wow.exe`; 81,781,968 bytes
  matching the management REA decode; install updated 2026-12-23). The
  `wow-patcher` 1.60.1.71427 record predates the install's auto-update and
  is stale — refresh it in that repo separately.
- Added 71619 to the `realm_version` verified tuple table (29 builds),
  sourced from the live binary's version string; descriptors for 71619 are
  still pending extraction.

## [2026-12-26] — BGS v2 Dialect Fixes (PLAN §A3/§A4/§A5/§A6)

### Fixed

- Login-queue pushes use the per-dialect wire shape: v2 clients receive
  `LogonQueueUpdateNotification { state = 1 }` on `AuthenticationListener`
  method 2 and an empty `NoData` `OnLogonQueueEnd` on method 3. Previously
  v1 `LogonQueueUpdateRequest` bytes went to v2 clients and the queue-end
  frame hardcoded the v1 listener hash (`dequeue_next`).
- `complete_authentication` stores `OnLogonComplete` in the queue entry of
  the session that completed authentication (matched by session id) instead
  of the first entry with a free slot.
- `RegisterUtilities`/`UnregisterUtilities` dispatch on the v1
  `GameUtilities` hash — they are 1.14.0+ v1 methods, not v2.
  `RegisterUtilities` answers `RegisterUtilitiesResponse { client_id }`;
  `UnregisterUtilities` is `NO_RESPONSE` per the 1.14.0 descriptor and no
  longer sends a frame.
- `GetAllValuesForAttribute` is handled on both hashes (v1 method 10, v2
  method 2) with an empty attribute-value list.
- `ProcessTask` (v2 realm commands) searches both the `attribute` and
  `payload` attribute lists of `ProcessTaskRequest`.
- AccountService dispatch is keyed on `(service_hash, method_id)`; the v2
  arms no longer share a `method_id`-only namespace with v1.
  `GetGameAccountInfo` decodes `GetGameAccountInfoRequest` and resolves the
  requested `GameAccountHandleV2` instead of ignoring the body and returning
  the first game account.
- `realm_version` serves verified version tuples for 28 descriptor-verified
  builds; unknown builds log a warning and v2 clients never receive a
  1.13.2 tuple.

### Changed

- Removed dead v2 service constants (`AUTHENTICATION_SERVICE`,
  `AUTHENTICATION_LISTENER`, `ACCOUNT_LISTENER` — descriptor names no
  examined client uses), their test, and the dispatcher arm.
- Added the ten v2 social service hashes (Friends/Presence/Whisper/
  Notification/BlockList/Report) from `bgs-dialects.md` with FNV-1a tests;
  the dispatcher logs them as known-but-unimplemented instead of "unknown
  service".
- Removed `LogonRequest` field 18 (`compatibility`) — no checked descriptor
  (1.13.2 through 1.15.8, v2 1.15.9/1.60.1/5.5.4) contains it.
- Proto messages added: `LogonQueueState`, `LogonQueueUpdateNotification`,
  `GetGameAccountInfoRequest`, `RegisterUtilitiesRequest`/`Response`,
  `UnregisterUtilitiesRequest`, `GetAllValuesForAttributeRequest`/
  `Response` (v1 and v2 variants).

### Security

- Updated dependencies clearing `cargo deny` advisories: rustls 0.23.49,
  rustls-webpki 0.103.17, serde_json 1.0.157 (RUSTSEC-2026-0649/-0650/
  -0659), tokio 1.54.2, webpki-roots 1.0.12, pin-project-lite 0.2.19
  (yanked 0.2.17 gone).
- Migrated `bgs-server`/`account-server` TLS off the rustls 0.23.49
  deprecated APIs (`ServerConfig::builder`, `ring::default_provider`). The
  ring provider stays per the dependency policy; its missing post-quantum
  key agreement is documented as an accepted limitation.
- Pruned the `deny.toml` ignore list: eight fixed/stale entries removed;
  the five lettre 0.11.x advisories (RUSTSEC-2026-0665 through -0669) are
  ignored with per-advisory justification — fixes ship only in 0.12 and
  Tavern sends server-generated mail over the SMTP transport only.
  `deny.toml` is now tracked in the repository.

## [2026-12-26] — BGS Dialect Review and Documentation Alignment

### Changed

- `PLAN.md` updated with the v2 game-client and desktop app gaps found in the
  December review: auth-token roles, external-challenge browser handoff,
  v2 queue notification shape, AccountService 99/103-108, GameUtilities
  dispatch keying, desktop SessionService schema/handlers, v1 AccountService
  45/46 and response wrappers, realm tuples, and verification coverage.
- `docs/bgs-protocol-versions.md` updated: current implementation status,
  v2 queue/account/session message shapes, v1 method deltas (1.14.4-1.15.8),
  and links to the canonical per-build protos and PLAN.
- `docs/protocol-overview.md`, `docs/architecture.md`, `docs/client-testing.md`,
  `docs/testing.md`, `docs/test-data.md`, `docs/plan.md`, `README.md`, and
  `AGENTS.md` updated for the three BGS dialects (v1 game client, v2 game
  client, v2 desktop app), transport/schema sources, migration count, and
  the current v2 verification status.

## [2026-11-02] — BGS Dialect Documentation Correction

### Changed

- `docs/bgs-protocol-versions.md` now separates three dialects (v1 game
  client, v2 game client, v2 desktop app) and records the verified
  boundary: the v2 game client set starts at 1.15.9.69722, 1.60.1.70009,
  and 5.5.4.70032, not at 1.14.0. Service hashes, method IDs, and v2
  message shapes were extracted from the shipped client descriptors.
- The document lists the v2 game-client gaps: missing account and
  game-utilities hashes, v2 `LogonRequest`/`LogonCompleteNotification`
  shapes, `ProcessTask` realm carrier, `ExternalChallenge` handoff, and
  the realm-version tuple.

## [2026-09-08] — Tavern Logo in Web UI and Emails

### Added

- Branding assets in `tavern-account/static/`, derived from
  `docs/assets/tavern-logo-monochrome.svg`: `tavern-logo-light.png` (black
  glyph) and `tavern-logo-dark.png` (white glyph) for the SPA, smaller
  `email-logo-*.png` copies for MIME embedding, and `favicon.svg`. New
  embedded handlers serve `/static/tavern-logo-*.png` and `/favicon.svg`;
  every page links the favicon.
- The welcome email now embeds the Tavern emblem as two CID inline
  images (black-on-light and white-on-dark) inside a `multipart/related`
  message, rather than a text `TAVERN` wordmark or a remote `<img>`. The
  header swaps between them under `prefers-color-scheme`, so the logo is
  self-contained and works without remote images.

### Changed

- The account SPA shows the emblem (theme-aware) on the landing page
  hero, the login, creation and device card headers, and the dashboard
  top bar. Landing and email use the large emblem; cards use a compact
  mark.
- Dashboard header redesigned around the emblem: a centered crest now
  overhangs the top bar's bottom edge into the content area, with the
  wordmark and user controls kept clear. The crest scales down on
  mobile so it does not collide with the hamburger or logout.
- `docs/spa-design.md` theme-alignment table updated to reference the
  two emblem PNG variants.

## [2026-09-08] — Mado Lint for Markdown

### Changed

- `docs/test-accounts.sql` is now excluded via `.mado.toml` instead of a
  separate ignore file, so the docs check runs as plain `mado docs/ README.md`.

## [2026-09-08] — TLS Listeners for Account and BGS Servers

### Added

- `account-server`: optional HTTPS. Setting both `TLS_CERT_PATH` and
  `TLS_KEY_PATH` (new `tavern-core` config keys) serves the axum app over
  TLS via a custom `axum::serve::Listener` wrapping the TCP listener in
  `tokio-rustls`; unset keeps plain HTTP. The ring `CryptoProvider` is
  installed as the process default at startup.
- `bgs-server`: the 1.13.2 TCP transport (port 1119) optionally performs
  a TLS handshake before the banner exchange when `BGS_TLS_CERT` and
  `BGS_TLS_KEY` are set, mirroring TrinityCore's bnetserver. Without them
  the listener stays plaintext for the synthetic test clients. The
  connection handler is now generic over the stream type.

## [2026-09-08] — TLS Provider Pinned to ring

### Changed

- Workspace `rustls` is now built with `default-features = false` plus the
  `ring`/`logging`/`tls12`/`std` features, and `tokio-rustls` is pinned the
  same way. This drops `aws-lc-rs`/`aws-lc-sys` (and their C/CMake build)
  from the dependency tree entirely, keeping Tavern Rust-native per the
  dependency policy. `sqlx` (`tls-rustls-ring`) and `lettre`
  (`default-features = false`) already used ring, so the whole tree is now
  on a single TLS provider.

## [2026-08-12] — Realm-Join Handoff + 1.13.2 ToS Gate

### Added

- `GameUtilities` `Command_RealmJoinRequest_v1` handler: the full
  pre-realm-join handoff — `Param_ServerAddresses` (zlib-compressed
  `JSONRealmListServerIPAddresses:` JSON), `Param_JoinSecret` (32 random
  bytes), `Param_RealmJoinTicket` (account handle echoed in
  `CMSG_AUTH_SESSION`), `Param_BnetSessionKey` (the BGS session key from
  `VerifyWebCredentials`). Unknown/absent realm addresses are rejected with
  a status-1 error frame.
- Per-build realm lists: the realm catalog version follows the client build
  (`session.build`) — 1.14.0/40618 clients get `1.14.0.40618`, everything
  else `1.13.2.<build>` — so the realm never shows a version mismatch.
- Realm-list JSON corrected to the canonical `JSON.RealmList` proto field
  names (`wowRealmAddress`, `cfgTimezonesID`, `version.versionBuild`,
  `name`, …), the shape the client's protoc-gen-json parser expects.
- Realm listener configuration: `REALM_ADDRESS` / `REALM_PORT` env vars
  (default `127.0.0.1:8085`) feed `Param_ServerAddresses`.
- 1.13.2 ToS (LEGAL) gate: accounts that have not accepted the current
  `TOS_VERSION` receive `authentication_state: "LEGAL"` with `next_url` +
  `legal_form` and no `login_ticket`; `POST /client/login/tos/accept`
  (JSESSIONID-bound, requires `accept_beula`/`accept_chat` = true) and
  `GET /legal/agreement/{version}` complete the flow (migration `0024`).
- `ClientRequest.client_info = 6` + `ClientInfo` proto messages matching
  the canonical `game_utilities_types.proto`.

### Changed

- `OnLogonComplete` push uses the `ON_LOGON_COMPLETE` constant (method 5,
  corrected from the shifted value 11).
- `load-test/bgs-client.py` exercises `Command_RealmJoinRequest_v1` and
  validates the handoff (ServerAddresses JSON decompression, 32-byte
  JoinSecret, ticket, session key).
- `bgs-server` keeps the 64-byte session key on the session and returns it
  as `Param_BnetSessionKey` at realm join.

## [2026-06-26] — Browser SPA + Wire-Format Corrections + BGS M17/M18

### Web UI

- SPA dashboard replacing SSR template. All data loaded via /api/ endpoints.
- Unified email-theme CSS across dashboard, landing, login, and creation pages.
  Dark mode with CSS variables matching the welcome email template.
- Login page: `<!-- prettier-ignore-start -->` prevents Askama expression
  breakage by prettier auto-formatting.
- Creation page: HTML form with multi-step wizard (country/DOB → name →
  credentials → password). CSRF token embedded in template.
- Landing page at `/` with sign-in and registration links.

### Wire-Format Corrections

- OAuth authorize two-hop: hop 1 sets `opt` cookie (not SESSIONID), hop 2 sets
  SESSIONID as session cookie, matching live Battle.net captures.
- ST query parameter: `#[serde(rename = "ST")]` for uppercase wire format.
- Consumer logic: validate client before burning one-time ST ticket.
- API response formats (UserResponse, DetailsResponse, EnvResponse,
  BootstrapResponse) match live Battle.net capture fields and casing.
- SSO cookies: added configurable `cookie_domain` to AppState.

### Bugs Fixed

- LoginForm deserialization panic: `platform_id`, `program_id`, `version`
  now default to empty string (serde(default)), fixing intermittent server
  crashes when TrinityCore srp_auth_client.py omitted these fields.
- Logout: uses actual session UUID instead of Uuid::nil().
- Dashboard redirect: unauthenticated /overview redirects to login page.

### BGS Transport (M17)

- `crates/tavern-bgs`: protobuf definitions from protobuf-decompiler output
  (compatible with 1.13.2 Vanilla through 4.4.2 Cata).
- Binary frame format: 2-byte BE header size + Header + body.
- FNV-1a 32-bit service hash verified against spec (ConnectionService
  = 0x65446991).
- `bin/bgs-server`: WebSocket server with subprotocol `v1.rpc.battle.net`,
  ConnectionService.Connect handler.

### BGS Authentication (M18)

- AuthenticationService.Logon: validates "WoW" program, generates 64-byte
  session key and login ticket, sends OnLogonComplete.
- GameUtilitiesService and AccountService stubs routed by service hash.
- Verified end-to-end with TrinityCore srp_auth_client.py.

### Tools

- `dev/srp_auth_client.py`: end-to-end SRP auth test against /bnetserver/login/
  and /bnetserver/login/srp/. Full BnetSRP6v2 handshake with M2 verification.
- `dev/fuzz.py`: input fuzzer hitting all endpoints with malformed JSON,
  oversized payloads, raw HTTP garbage, and malicious SRP proofs.

## [Unreleased]

### Added

- **WoW Classic 1.13.2 game client interop**:
  - `/client/login/external` handler in `tavern-account` accepting plaintext
    email/password login with `auth.permit`/`remember.auth.permit` response
    fields and `JSESSIONID` cookie
  - Raw TCP BGS transport on port 1119 (`bin/bgs-server/src/tcp_transport.rs`)
    with WoW banner exchange (`WORLD OF WARCRAFT CONNECTION - SERVER TO
    CLIENT - V2`) and opcode multiplexer (0x3048-0x3052)
  - Two-step BGS v1 authentication: lean `Logon` (method 1) returns `NoData`,
    `VerifyWebCredentials` (method 7) validates login tickets against
    `service_tickets` table and pushes `OnLogonComplete`
  - `VerifyWebCredentialsRequest` proto message
  - BGS v1 service hash constants (`AuthenticationServer` 0x0DECFC01,
    `AuthenticationClient` 0x71240E35, `GameUtilities` 0x3FC1274D,
    `AccountNotify` 0x54DFDA17, `ChallengeNotify` 0xBBDA171F) with FNV-1a
    verification tests
  - `LogonResult` proto field numbers corrected to BGS v1 (12 fields,
    `EntityId`-based account/game account IDs, `sso_id`/`sso_secret`/
    `restricted_mode` fields)
  - `GameUtilities::ProcessClientRequest` realm-list handler
    (`bin/bgs-server/src/game_utilities.rs`) supporting
    `Command_RealmListTicketRequest_v1` and `Command_RealmListRequest_v1`
    with zlib-compressed `JSONRealmListUpdates` response
  - `AccountService` method-ID-aware stubs (13/25-37/44) with named logging
- **WoW Classic 1.14.0 web SRP login support**:
  - `GET /login/` route handling `?externalChallenge=login&app=wow` query
    params for the 1.14.0 game client's embedded browser SRP flow
  - SRP version auto-detection: game-client SRP uses `version: 1, iterations:
    1`, browser + 2.5+/3.4/3.4 clients continue with `version: 2, iterations:
    15000`
  - `SrpChallengeRequest` accepts `program_id`/`platform_id`/`version`/
    `account_name` fields from 1.14.0 client
- **Multi-version transport coexistence**: WebSocket on port 8119 (BGS v2,
  desktop app) + raw TCP on port 1119 (BGS v1, game client), configurable via
  `TCP_BIND_ADDR` env var

### Changed

- `tavern-bgs` service hash constants renamed for clarity: v1 constants use
  `_V1` suffix, v2 constants retain original names
- All BGS handler functions return `Vec<Bytes>` — response frames are now
  written to the transport instead of being discarded
- `bgs-server` connects to Postgres (`DATABASE_URL`) for ticket validation
  in `VerifyWebCredentials`
- Replaced `jactionlint` with `arbitre` (upstream rename, v3) for
  GitHub Actions workflow linting; `.mise.toml` now declares `arbitre`.

### Fixed

- BGS response frames were serialized but never written to the WebSocket
  or TCP transport (all `handle_*` functions used `let _frame = ...`)

### Security

- `VerifyWebCredentials` atomically consumes login tickets via
  `service_tickets::consume`. Invalid, expired, or already-used tickets are
  rejected with a status 1 error frame.

### Recent (2026-07-09, post-CHANGELOG update)

- **LogonResult proto correction**: removed `sso_id`/`sso_secret` (never in
  LogonResult; they are in `GenerateSSOTokenResponse`). Added `client_id` at
  field 11 for 1.14.0 backward-compatibility. Verified against
  protobuf-decompiler extracted schemas.
- **17 v1 service hash constants**: added `ClubMembershipService`,
  `ClubMembershipListener`, `FriendsService`, `FriendsNotify`,
  `PresenceService`, `PresenceListener`, `ReportService`, `Resources`,
  `UserManagerNotify`. All recognized in dispatch table.
- **GenerateSSOToken handler** (method 5): issues 16-byte `sso_id` +
  32-byte `sso_secret` for authenticated sessions.
- **GenerateWebCredentials handler** (method 8): issues opaque WEB_TOKEN for
  launcher-login handoff (desktop app BGS v2 → game client BGS v1).
- **SelectGameAccount handler** (method 9): acknowledges game account
  selection with NoData.
- **LogonUpdate dispatch** (method 10): no-op for server-bound updates.
- `SelectGameAccountRequest` proto message added.
- All 8 `AuthenticationServer` methods dispatched.

### Next

- **Integration testing**: deploy and test against unmodified 1.13.2 and
  1.14.0 clients. Validate wire formats with captured traffic.

- Wire-format correction (M12): form-encoded login flow (`POST
  /login/{locale}/` + `POST /login/{locale}/password`), `{inputs:[...]}`
  SRP challenge format, csrf_token correlation, 302 redirects,
  `authentication-state`/`error-code` response headers, service ticket
  format `<REGION>-<32hex>-<accountId>`, authorization code format
  `<REGION>STP<34-uppercase-alnum>`, SSO cookies (`login.key`, `opt`),
  OAuth callback (`GET /callback/oauth2/code/account-settings`),
  `POST /api/` bootstrap, `POST /api/logout`
- Session infrastructure (M13): `SESSIONID` cookie (base64 UUID, 30-min
  TTL, HttpOnly), `XSRF-TOKEN` cookie + `X-XSRF-TOKEN` header double-submit
  CSRF, session-based `/api/*` auth replacing `X-Account-Id` header
- Phoenix client secret seeded via migration `0005` (SHA-256 hash)
- Battle.net-specific JWT claims: `client_roles`, `account_roles`,
  `authorities`, `programs`, `env`, `active`, `account_authorities`,
  `client_authorities`, `account_id`, `username` (31 claims total: 7
  always present, 24 optional)
- Token format: `token_type: "bearer"` (lowercase), `expires_in: 86399`
- Signing key metadata sidecar (`keys/signing.pem.meta`): project,
  environment, kid, purpose, created, note. Server logs a warning at
  startup for demo/test keys
- Demo signing key at `keys/signing.pem` with default path `keys/signing.pem`
- `KeyMeta` type in `tavern-core` for loading and checking key metadata
  - `oauth2c` validation for `client_credentials` and `token-exchange` grants
  - Desktop app OAuth (M19): `POST /sso` `client_sso` grant, RFC 8693
      token-exchange `requested_token_type` validation, `prompt=none` and
      `cookietoken` handling on `/authorize`
  - Device authorization (RFC 8628): `POST /device/code`, `POST /device/approve`,
      `device_code` grant at `/token`, `device_authorizations` table and
      repository, advertised in OIDC discovery
  - Key metadata tests (51 total tests)

- **Performance and observability (Phases 0-8)**:
  - `tavern-observability` crate: OpenTelemetry metrics via OTLP/HTTP export
    to a collector, exposing `http.server.request.count`,
    `http.server.request.duration`, `tavern.srp.verify.duration`, and
    `db.client.connections.usage` (per-service pool gauge). Kubernetes health
    probes (`/health`, `/ready`, `/startup`) on all three binaries.
  - `tavern-db::PoolConfig` with `from_env()`: configurable pool tuning via
    `DB_POOL_MAX_CONNECTIONS` and related env vars. Default kept at 8 for
    backward compatibility.
  - `load-test/login-harness.py`: concurrent SRP login load test measuring
    throughput and latency percentiles. `load-test/seed-loadtest-accounts.py`:
    seeded account generator for scale testing.
  - BGS per-connection session ownership: removed global `Mutex<HashMap<>>`;
    each WS and TCP connection task owns its `BgsSession`. All 17 handlers
    now take `&mut BgsSession` directly.
  - SRP offload: `ServerSession::new` and `verify` run on
    `tokio::task::spawn_blocking`, freeing the async runtime during 2048-bit
    modular exponentiation (~69ms per modpow).
  - In-memory map eviction: background reaper (60s interval) removes expired
    `challenges`, `bnet_sessions`, and `creation_sessions` entries. Per-email
    rate limiting rejects duplicate challenges.
  - CSPRNG correctness: `session_key` and `sso_secret` generation replaced
    64/32 UUID-loop patterns with single `rand::thread_rng().fill_bytes()` calls.
  - OAuth caching: `moka::sync::Cache` (5-min TTL) for client lookups on the
    `/token` hot path. JWKS precomputed at startup and served from
    `OAuthState.jwks_json`.
  - `bnet_sessions` and `challenges` maps converted from
    `std::sync::Mutex<HashMap>` to `dashmap::DashMap`, eliminating Mutex
    contention (~26% throughput improvement; 16→20 rps at 100 concurrent).
  - `dev/otel.sh` + `dev/otel-collector-config.yaml`: local OpenTelemetry
    Collector for development. `dev/db.sh` postgres image switched to
    `postgres:16` (Debian). Test client M2 hex padding fix in
    `dev/srp_auth_client.py`.
  - `docs/performance-scaling.md`: concurrency analysis, implemented phases,
    measurements, and remaining deployment-side items.

### Changed

- `.sqlx/` added to `.gitignore`; query cache removed from tracking. CI
  builds that need offline mode should set `SQLX_OFFLINE=true` and
  regenerate the cache before building.
- Updated README status to MVP complete, added running instructions and
  current grant types
- Filled in `docs/oauth-oidc-implementation.md` with implementation details
  (endpoints, grant types, tokens, claims, signing keys, error format)
- Updated `docs/plan.md`: M0-M13 marked complete, M12/M13 verification gates
  checked, Claims struct listing updated to 31 fields, M14/M15/M17/M18/M19
  status reconciled with the running code
- Updated `docs/architecture.md` status to implemented
- Updated `docs/plan.md` to note M12 and M13 as done
- Updated CHANGELOG.md with M12-M13 entries and recent fixes

### Fixed

- Authorize endpoint: capture-accurate two-hop redirect (302 → sets
  `SESSIONID` cookie → strips ST → 303 with code + state), see
  `docs/plan.md` §D. Both hops now set `SESSIONID` cookies matching
  A.5–A.6 from the captured trace.
- Discovery document: added missing `end_session_endpoint`,
  `device_authorization_endpoint`, `subject_types_supported`; expanded
  `response_types_supported` from `["code"]` to `["code", "code id_token",
  "id_token", "token id_token"]` matching the captured OIDC configuration.
- Userinfo response: all 13 fields from the capture (`sub` as string, `id`,
  `battletag`, `first_name`, `last_name`, `email`, `mobile_number`,
  `account_identifier`, `country_id`, `birth_date`, `country_code`,
  `employee_flag`, `verified_email_address_flag`).
- Account domain type and `issue_tokens`: `first_name`, `last_name`,
  `birth_date`, `mobile_number`, `country_id` fields added to `Account`,
  migration `0006_account_profile_fields`, repository queries, and JWT
  claims propagation.
- Bootstrap response (`POST /api/`): `accountId` in camelCase (was
  snake_case), added `accountCompletion` and `userIp` fields per capture.
- Management API XSRF enforcement: all `/api/*` endpoints except
  `POST /api/` (bootstrap) and `GET /api/user` now require
  `X-XSRF-TOKEN` header matching the `XSRF-TOKEN` cookie. Returns 400
  on mismatch.
- `azp` and `aud` claims removed from access tokens per capture (present
  only in ID tokens)
- Userinfo returns 403 for M2M tokens per capture (was 401)
- Client credentials grant reads `client_id` from resolved Basic auth,
  not form body
- Token-exchange M2M path uses resolved `client_id` from Basic auth
- Migration version collision: `0006_device_authorizations.sql` renumbered
  to `0008_device_authorizations.sql`. Two migrations shared version `6`, which
  made `sqlx::migrate!` fail with `VersionMismatch(6)`.
- Creation-flow integration test now sends `multipart/form-data` (the wire
  format the step handlers expect). The prior test posted JSON to
  multipart-only handlers and failed with 400. `SQLX_OFFLINE=true` test
  compiles: the one test-side `sqlx::query!` was demoted to a runtime
  `sqlx::query`. Lint: `css` added to mado `MD040` allowed languages;
  `dev/fuzz.py` bare `except` and `dev/` ruff findings fixed.
