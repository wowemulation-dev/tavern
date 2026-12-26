# Tavern Dialect Support Plan

> **Status:** active (updated 2026-12-26). Supersedes the dialect sections of
> `docs/bgs-protocol-versions.md` as the work list; that document remains the
> protocol reference. The historical milestone plan lives in
> `docs/plan.md` (M0-M20, complete).
>
> Protocol sources: `management/src/reverse-engineering/wow-classic/
> bgs-dialects.md`, `v2-capture-run.md`, `1.14.0/40618/`,
> `battle.net/bna/2.50.6/16125/specification/`, and the canonical
> per-build schemas in `protobuf-decompiler/output/<build>/bgs/low/pb/client/`.

## Goal

Tavern supports **all available client dialects**:

| Dialect | Clients | Auth service hash | Transport |
| --- | --- | --- | --- |
| v1 game client | 1.13.0-1.15.8, 2.5.3, 3.4.3, 4.4.2, 5.5.3 | `0x0DECFC01` | raw TCP/TLS 1119, WoW banner, Aurora frames |
| v2 game client | 1.15.9+, 1.60.1.x (Forever), 5.5.4+ | `0xC02F8216` | raw TCP/TLS 1119, same banner (post-TLS mux unverified) |
| v2 desktop app | bna 2.50.6 (Phoenix) | `0xC02F8216` | WebSocket |

The v2 game client and the desktop app share the `v2.client` authentication
message family (verified in the bna 2.50.6 routing table). They differ in
the session services, the account hash, the transport, and the Phoenix
app-level RPCs. One v2 proto module serves both.

Descriptor-level facts are verified for 1.15.9.69722, 1.60.1.70009/70245/70707,
and 5.5.4.70032. The pinned current Forever target is 1.60.1.71619; its
descriptors are not extracted yet. 1.60.1.70245 and 70707 add `AccountService.
GetAuthorizedData` (99) and friends labels compared with 1.15.9; build
70009 does not carry those additions.

## Landed (November 2026)

| Commit | Change |
| --- | --- |
| `b64011f` | v2 game-client BGS dialect: hashes, method IDs, proto messages, dialect dispatch, LogonRequestV2, OnExternalChallenge, VerifyAuthToken, GenerateAuthToken, LogonCompleteNotification/LogonRecord, ProcessTask, AccountService 1/101/201/203, v2_auth_tokens, realm_version tuples for 40618/69722/70245 |
| `53b38ef` | v2 AccountService response shapes for 1/101/201/203 |
| `01d6af9` | GameUtilities dispatch keyed on `(service_hash, method_id)` |
| `e2379bb` | v2 auth token read from `authToken` query param and bound at web login (direct `/client/login/external` path only) |

The v2 implementation is **not live-verified** against a real client, and
no Rust or load-test regression covers the v2 paths yet. Several v2 message
shapes and dispatch arms are still wrong; the sections below record the
gaps found in the 2026-12-26 review.

`docs/bgs-protocol-versions.md` and the other Tavern documents were aligned
with this plan on 2026-12-26. Keep their status tables and gap lists refreshed
as the items below land.

## Current state matrix

| Surface | v1 game client | v2 game client | v2 desktop app |
| --- | --- | --- | --- |
| In-client login (`/client/login/external`) | done, live-verified (1.13.2) | not verified; v2 browser leg uses the web flow (see A2) | n/a (web only) |
| Web SRP / browser login | done for 1.13/1.14 routes | server route exists; v2 token binding missing on web SRP, OAuth, and authenticator paths | done |
| BGS logon (`Logon` method 1) | done | implemented (`LogonRequestV2`), **ignores `LogonOptions.auth_token`** | same shared path |
| Logon completion push | done (`LogonResult`) | implemented (`LogonCompleteNotification`/`LogonRecord`), capture-unverified | same shared path |
| External challenge handoff | n/a | implemented push, **URL points at POST-only `/client/login/external`** | shared |
| Credential verification | done (`VerifyWebCredentials` 7) | handlers exist (`VerifyAuthToken` 2, `GenerateAuthToken` 3); **token model incomplete** | shared |
| Account state | partial: 13/30-34 implemented, wrappers wrong for 33/34; 25/26/35/37/44 empty stubs; 15/45/46 missing | 1/101/201/203 shapes implemented; 99/103-108 missing; request bodies ignored | v1 hash `0x62DA0891` handled by v1 path |
| Realm list / join | done (`ProcessClientRequest`) | `ProcessTask` implemented, shared command logic, capture-unverified | n/a |
| GameUtilities other methods | 1.14+: `RegisterUtilities`/`UnregisterUtilities` **mis-keyed to v2 hash**; `GetAllValuesForAttribute` unhandled | `GetAllValuesForAttribute` (2) unhandled | same |
| Session service | n/a | n/a | create/restore/destroy partial; **proto shapes wrong, restore broken, destroy sends no response, methods 4-6 missing** |
| Queue pushes | done (methods 12/13) | **sends v1 `LogonQueueUpdateRequest`; end frame uses v1 listener hash** | same shared path |
| Friends / presence / whisper | logged only | hashes absent, logs "unknown service" | partial / logged only |

## A. v2 game client: remaining work (P0)

### A1. Auth token model

The bna 2.50.6 credential-store model separates two token roles, and the
current implementation conflates them:

1. **Cached auth token.** `LogonRequestV2.logon_options.auth_token` carries
   a previously issued token. A valid token logs in without a challenge.
   The client obtains it from `GenerateAuthToken` after a successful logon
   and stores it; a subsequent logon submits it in `LogonOptions.auth_token`.
   If it is expired or invalid, the server pushes `OnExternalChallenge`.
2. **External challenge token.** The `OnExternalChallenge` notification
   carries `request_token` and the web login URL; after the browser login the
   client presents `auth_token` through `VerifyAuthToken` (per the
   `bgs-dialects.md` sequence). The token provenance and browser callback are
   not captured yet; confirm with the live capture.

Work:

- `handle_logon` never reads `req.logon_options.auth_token`. Implement
  token-based logon: validate the cached token against its account, complete
  authentication and push `OnLogonComplete`; otherwise mint a challenge token
  and push `OnExternalChallenge`.
- `handle_generate_auth_token` mints a random token that is not persisted or
  tied to the session/account. Mint and store a long-lived, revocable token
  for the authenticated account (and reject unauthenticated calls).
- Do not reuse `v2_auth_tokens` single-use, 5-minute rows for cached auth
  tokens. Add a token kind/expiry (or a second table) so challenge tokens
  stay single-use and short-lived while cached tokens survive reconnects.
- `VerifyAuthToken` should validate the token presented in the session,
  including rejecting a token minted for another session if the flow is
  session-bound. Confirm the exact token format expected by the client with
  the capture (opaque bytes or JWT bytes both fit the proto; the client
  treats `auth_token` as bytes).

### A2. External challenge browser handoff

`handle_logon` builds:

```text
{WEB_LOGIN_BASE_URL}/client/login/external?externalChallenge=login&app=wow&authToken={token}
```

Problems:

- `/client/login/external` is the 1.13.2 JSON API, registered as `POST` only.
  A browser GET cannot complete it, and its JSON envelope (`account_name`,
  `password`) is not a browser login page.
- The 1.14.0 management docs describe web login entry
  `GET /login/?externalChallenge=login&app=wow` and `POST /login/srp`, with
  `/bnetserver/login/` on the SRPv2 line (the management docs disagree on the
  exact proof endpoint; verify against the real client). The 1.15.9-line
  capture (`era-70003`) shows TLS to `oauth.battle.net`; the 1.60.1 capture
  (`forever-70291`) shows TLS to `oauth.battle.net` and
  `oauth.integration.battle.net`. The exact `payload_type`/`payload` URL
  format and token callback are unverified.
- `e2379bb` binds the token only in `post_client_login` (the 1.13.2 JSON
  path). The web SRP path (`login.rs`), OAuth authorize path, and the
  authenticator branch (`pending_authenticators` stores only `account_id`,
  and `post_client_authenticator` never binds a token) do not bind it.
- `LoginExternalQuery` invents the `authToken` parameter name. Treat it as a
  placeholder until the capture shows the real parameter.

Work:

- Capture one real 1.15.9 or 1.60.1 login per `management/src/
  reverse-engineering/wow-classic/v2-capture-run.md` and record the exact
  challenge URL, browser requests, token format, and the message that
  completes the flow (`VerifyAuthToken` vs direct `OnLogonComplete`).
- Point `ExternalChallengeNotification.payload` at the real login URL and
  route it to a browser-capable login flow.
- Carry the challenge token through ToS, authenticator, web SRP, and any
  OAuth completion path, and bind it to the winning account at `DONE`.
- Extend `pending_legal` / `pending_authenticators` state to preserve the
  token through every early-return path.

### A3. v2 queue notifications

The 1.15.9/1.60.1 descriptors define:

```protobuf
// bgs.protocol.authentication.v2.client
message LogonQueueState {
  optional uint32 position = 1;
  optional uint64 estimated_queue_exit_time_s = 2;
  optional uint64 exit_time_deviation_s = 3;
}

message LogonQueueUpdateNotification {
  optional LogonQueueState state = 1;
}
```

`OnLogonQueueEnd` (method 3) returns `bgs.protocol.NoData` (empty body), not
a v1 queue message.

Current code sends v1 `LogonQueueUpdateRequest` bytes directly to v2
clients (missing the field-1 wrapper), and `dequeue_next` hardcodes
`AUTHENTICATION_CLIENT_V1` for the end frame even for v2. `LogonRequestV2`
has no `allow_logon_queue_notifications` field, so the queue branch is
unreachable for v2 clients.

Work:

- Add `LogonQueueState` and `LogonQueueUpdateNotification` to `bgs.proto`.
- Send the v2 notification body on `0xAUTHENTICATION_LISTENER_V2` (method 2)
  and an empty `NoData` end frame on method 3.
- Fix `dequeue_next` to use `queue_push_params(entry.dialect)` for the
  listener hash and method IDs.
- Decode `LogonQueueUpdateNotification` in tests and assert exact bytes.
- Decide v2 queue admission policy (no opt-in bit in `LogonRequestV2`) and
  verify against the client capture.
- Fix `complete_authentication` queue matching: it currently picks the first
  entry with `on_logon_complete.is_none()` instead of the current session.

### A4. AccountService v2

The 1.15.9 descriptor defines these v2 methods:

| ID | Method | Request fields | Response fields |
| --- | --- | --- | --- |
| 1 | `GetSignedAccountState` | empty | `token = 1` |
| 99 | `GetAuthorizedData` | 1.60.1.70245+ only | `data = 1` repeated |
| 101 | `GetAccountInfo` | empty | `info = 1` (`AccountInfo`) |
| 103 | `GetOptIns` | empty | `opt_ins = 1` |
| 104 | `GetRestriction` | empty | `restrictions = 1` repeated |
| 105 | `GetSecurityStatus` | empty | `status = 1` |
| 106 | `GetCAIS` | empty | `cais = 1` |
| 107 | `GetParentalControl` | empty | `control = 1` |
| 108 | `GetGameAccountLinks` | empty | `links = 1` |
| 201 | `GetGameAccountInfo` | `game_account = 1` required | `info = 1` |
| 203 | `GetGameAccountRestriction` | `game_account = 1` required | `restrictions = 1` |

Current gaps:

- `handle_account_service` dispatches on `method_id` alone, not
  `(service_hash, method_id)`. A v1 method ID that collides with a v2 ID
  can take the wrong arm. Key v1 and v2 arms on the service hash.
- Missing constants and handlers for 99 (1.60.1.70245+), 103-108.
- `GetGameAccountInfoRequest` is not in `bgs.proto`; the handler ignores
  the request body and returns the first game account. Decode the request
  and resolve the requested `GameAccountHandle` (v2 varint handle).
- `GetSignedAccountStateResponse.token` is populated with `battle_tag`,
  which is not a signed state. Return a real signed token or confirm the
  client ignores the value; do not leave it as `battle_tag`.
- Populate `AccountInfo` from the account row where available (country,
  legal locale, birthdate, flags) instead of hardcoded region values.
- `VariantV2` in `bgs.proto` should be a `oneof type` like the client's
  `bgs.protocol.v2.Variant` (wire-compatible for single-field values, but
  keeps the generated API honest).

### A5. GameUtilities dispatch fixes

- `RegisterUtilities` (11) and `UnregisterUtilities` (12) belong to the
  **v1** `GameUtilities` (`0x3FC1274D`), added in 1.14.0. The current match
  arms key them to `GAME_UTILITIES_V2`, so 1.14+ v1 clients never reach
  them and the v2 arm serves an unsupported method. Move both arms to the
  v1 hash and use the 1.14.0 messages:

```protobuf
// 1.14.0+ v1 GameUtilities
message RegisterUtilitiesRequest {
  repeated bgs.protocol.Attribute attribute = 1;
  optional fixed32 program = 2;
}
message RegisterUtilitiesResponse {
  optional string client_id = 1;
}
message UnregisterUtilitiesRequest {}
```

  The current handler encodes a v1 `ClientResponse` with `Param_ClientId`;
  that is not the `RegisterUtilitiesResponse` shape. Return
  `RegisterUtilitiesResponse { client_id = 1 }`.
- v2 `GameUtilities` has only `ProcessTask` (1) and
  `GetAllValuesForAttribute` (2). Handle method 2 (empty attribute value
  list is a valid response) or return an explicit response instead of
  falling through as unknown.
- v1 `GameUtilities` keeps `GetAllValuesForAttribute` (10) from 1.14.0;
  handle it as well.
- Verify whether v2 realm commands arrive in `ProcessTaskRequest.attribute`
  or `.payload`; the handler currently reads only `attribute` and ignores
  `payload`. Add both lists to the test fixtures.

### A6. Proto, hash constants, and build tuples

- Remove dead desktop constants from `crates/tavern-bgs/src/service_hash.rs`:
  `AUTHENTICATION_SERVICE = 0x7F55071D`,
  `AUTHENTICATION_LISTENER = 0x55776BBA`, `ACCOUNT_LISTENER = 0x98F9BD46`.
  They hash descriptor names no examined client uses. Delete the matching
  `authentication_service_v2_hash` test and the dispatcher arm that routes
  `AUTHENTICATION_SERVICE`.
- Update stale comments in `service_hash.rs` and `bgs.proto`: the v2
  section still says "Battle.net desktop app / Phoenix" and the v1
  `LogonResult` comment says newer Classic generations use BGS v2.
- Add the v2 social/service hashes from `bgs-dialects.md` so the dispatcher
  logs them as known instead of `unknown service`: Friends 0x5869BE8C /
  Listener 0xDBC01A89, Presence 0x138D200C / Listener 0xF4729709, Whisper
  0xFEE1AA14 / Listener 0x62615E21, Notification 0xF8E1EB98, BlockList
  0x8E8F5FB0 / 0xB5DD8A75, Report 0xC341E463. Add FNV-1a tests for each.
- Remove `LogonRequest` field 18 (`compatibility`): no checked descriptor
  (1.13.2 through 1.15.8, v2 1.15.9/1.60.1/5.5.4) contains it. Field 16
  (`phone_number`) starts in 1.14.0; field 17 (`auth_platform`) starts in
  1.14.4.
- `realm_version()` in `game_utilities.rs` currently maps only 40618,
  69722, and 70245, and silently returns `(1, 13, 2, build)` for every other
  build. Populate verified tuples from `management/.../build-map/` and the
  descriptor outputs (1.13.2, 1.14.0-1.14.4, 1.15.0-1.15.9, 1.60.1,
  5.5.3/5.5.4, 2.5.3/3.4.3/4.4.2). For an unknown build, log a warning and
  derive a safe tuple; never advertise a 1.13.2 tuple to a v2 client.
- Extract descriptors for 1.60.1.71619 (pinned Forever target) to confirm the
  v2 service/method set and add its realm tuple.

## B. v2 desktop app (P1)

The desktop app shares the v2 auth path (A1-A3) and uses the v1 account hash
`0x62DA0891`. Its `SessionService` implementation is incomplete and the
current proto does not match the bna 2.50.6 schemas
(`bgs/low/pb/client/api/client/v2/session_service.proto`,
`session_types.proto`, `session_listener.proto`).

### B1. SessionService proto and handlers

Replace the tavern-invented session messages with the bna 2.50.6 definitions:

- `CreateSessionRequest` field 1 is `account.v2.GameAccountHandle` (varint
  `id`/`title_id`), not the v1 fixed32 `GameAccountHandle`; field 2 is
  `CreateOptions { string mac_address = 1; }`, not `SessionOptions`.
- `CreateSessionResponse` uses `SessionId` with field 2 as
  `GameAccountHandleV2`, and `SessionVariables` with
  `creation_timeout_s = 1`, `recommended_mark_alive_interval_s = 2`,
  `max_mark_alive_interval_s = 3` (not `keep_alive_interval`/`idle_timeout`).
- `RestoreSessionRequest` is `{1 identity: account.v2.Identity,
  2 session_key: bytes, 3 options: RestoreOptions, 4 state_options:
  StateOptions}`. The current handler decodes the body as `SessionId`, which
  is wrong. `RestoreSessionResponse` is `{1 session_id, 2 variables}`.
- `DestroySession` must return a `NoData` response frame; it currently
  returns an empty frame list.
- Add `GetSignedSessionState` (4), `GetSessionState` (5), and
  `MarkSessionAlive` (6) with their request/response messages.
- Delete `UpdateSessionRequest`; it is not in the v2 descriptor.

### B2. SessionListener pushes

Register method IDs and notification messages from `session_listener.proto`:

| Method | Name |
| --- | --- |
| 1 | `OnSessionCreated` (`SessionCreatedNotification`) |
| 2 | `OnSessionDestroyed` (`SessionDestroyedNotification`) |
| 4 | `OnSessionGameTimeWarning` (`SessionGameTimeWarningNotification`) |
| 5 | `OnSessionQueueUpdated` (`SessionQueueUpdatedNotification`) |
| 6 | `OnSessionQueueEnd` (`SessionQueueEndNotification`) |

Push `OnSessionCreated` after `CreateSession`/`RestoreSession` and
`OnSessionDestroyed` after `DestroySession` on hash `0xBCA72135`.
`SESSION_LISTENER_V2` is currently grouped with "known v1 service (not
implemented)" and returns empty.

Acceptance: bna 2.50.6 logs in, receives `LogonCompleteNotification`, creates
or restores a session with the v2 shapes, receives `OnSessionCreated`, and
cleanly destroys it.

## C. v1 and 1.14.x line (P1)

### C1. AccountService 45/46 (1.14.4+)

`GetAccountInfo` (45) and `GetAccountPlatformRestrictions` (46) exist in
1.14.4 and the later v1 builds (descriptor-verified in 1.15.0–1.15.3,
1.15.8, 3.4.3, 4.4.2, 5.5.3); 1.13.2-1.14.3 do not have them. Tavern's
handler falls through to "unknown" and returns an empty response. Add both
method IDs and handlers using the 1.14.4/51829 descriptor shapes
(`GetAccountInfoRequest { account_id = 1 }`,
`GetAccountInfoResponse { account_info = 1 }`,
`GetAccountPlatformRestrictionsRequest { account_id = 1 }`,
`GetAccountPlatformRestrictionsResponse { restriction_info = 1 }`).

Also fix the v1 AccountService wrapper shapes that the 1.13.2+ client calls:

- `GetGameTimeRemainingInfoResponse` field 1 is a `GameTimeRemainingInfo`
  message (`minutes_remaining = 1`, `parental_daily_minutes_remaining = 2`,
  `parental_weekly_minutes_remaining = 3`), not scalar fields at the top
  level.
- `GetGameSessionInfoResponse` is `{ session_info = 2: GameSessionInfo }`;
  the handler currently sends `GameSessionInfo` directly.
- Add `GetGameSessionInfo` response wrapper and the missing v1 methods 15
  (`IsIgrAddress`) and 35/37/44 behavior where the client expects real data
  or a valid empty response.

### C2. Resources 2 GetTitleIcons (1.14.4+)

`Resources` (`0xECBE75BA`) method 2 `GetTitleIcons` is unhandled; the service
is logged as "known v1 service (not implemented)" and returns empty. Add the
method constant and a response that serves an empty title-icon list (title
content handles are optional if the realm list does not reference them).

### C3. Auth method removals are benign (document only)

1.14.4 drops `GenerateSSOToken` (5), so the session-restore handler is
unreachable for that build; restore goes through
Generate/VerifyWebCredentials (8/7). The same removals apply to 1.15.0-1.15.8
and 3.4.3/4.4.2/5.5.3. No handler removal is needed; the handler simply
never fires.

### C4. WPP and management coordination

- WPP (`wpp-patches` branch) registers 1.14.4.51829, 1.15.1.53181,
  1.15.9.69722, 1.60.1.70245, and 5.5.4.70032, and has dedicated opcode
  modules for 69722, 70032, and 70245 (per `bgs-dialects.md`). Register the
  pinned Forever build 1.60.1.71619 and verify it against the 70245 table.
- `V1_60_1_69876` uses a guessed opcode table and handlers fall back to
  `V12_0_0_65390`; binary-verify the 1.60.1 table.
- Dedicated `V1_14_2_42597` and `V1_14_3_49821` modules are still needed
  (WPP borrows TBC/WotLK modules for those builds).
- The only Battle.net parser (`WowPacketParserModule.BattleNet.V37165`) is a
  bit-packed legacy decoder; it cannot decode protobuf BGS frames. A
  protobuf BGS decoder is required for client-side validation.
- `fix/1.13`, `fix/1.14`, and `fix/shared-fixes` duplicate the same patches;
  merge `fix/shared-fixes` first and rebase.
- Push `master` and `wpp-patches` to `origin`.
- Split `management/src/reverse-engineering/wow-classic/1.14.4/51829/index.md`
  into `coverage-state.md`, `opcode-space.md`, and `file-formats-map.md`
  like the sibling 1.14.x builds.

## D. Verification

### D1. Regression harness

- Add Rust tests for v2 `LogonRequestV2` decode, `OnExternalChallenge`
  encoding, `VerifyAuthToken`, `GenerateAuthToken`, cached-token logon,
  `LogonCompleteNotification`/`LogonRecord`, `ProcessTask`, v2 queue
  notifications, and v2 AccountService methods.
- Extend `load-test/bgs-client.py` with v2 game-client and desktop flows.
  The load-test client is still v1-only and its restore flow sends a v1
  `SessionId` body to the removed `0x7E9859A3` hash. That matches neither the
  1.13.2 client (no session service descriptor) nor the bna desktop
  `RestoreSessionRequest` `{identity, session_key, options, state_options}`
  under `SESSION_SERVICE_V2` (`0x7B37D770`). Rebuild restore against the
  actual dialect shape (or drop it if no client exercises it) and add the v2
  listener/methods.
- Extend `docs/testing.md` and `docs/client-testing.md` with the v2 flow
  assertions and the capture checklist.

### D2. Live captures

In order:

1. **Synthetic v2 client** over WebSocket (and TCP) for A1-A5 and B.
   Each step asserts the exact frame bytes.
2. **Real 1.13.2 client**: unchanged baseline; must keep passing.
3. **Real 1.15.9 client**: first v2 build; confirms the dialect boundary at
   1.15.9.69722 and the browser leg / post-TLS framing.
4. **Real 1.60.1 (Forever) client**: full login -> realm list -> realm join
   handoff over raw TCP 1119; verify the v2 logon frames, token flow, and
   `ProcessTask`. Capture per `v2-capture-run.md`.
5. **Real bna 2.50.6 desktop client**: logon + session flow over WebSocket.
6. **1.60.1.71619** (pinned Forever target) and **5.5.4.70032**: confirm the
   same v2 service/method set and realm tuples.

### D3. Documentation refresh

- `docs/bgs-protocol-versions.md`, `docs/protocol-overview.md`,
  `docs/architecture.md`, `docs/client-testing.md`, `docs/testing.md`,
  `docs/test-data.md`, `docs/plan.md`, `README.md`, and `AGENTS.md` were
  aligned with this plan on 2026-12-26.
- Update their status tables, gap lists, and source references after the
  fixes land.
- Update `management/src/reverse-engineering/wow-classic/bgs-dialects.md`
  with the v2 queue notification shape, account request fields, and session
  service facts once verified.

## Out of scope

- The world/game server (tavern stops at the realm-join handoff).
- TACT/CDN and patch delivery.
- Retail 2.4.3/3.3.5a 256-bit realm SRP6.
- Phoenix app-level RPCs until the desktop app is a first-class target.
- Real per-account authenticator MFA (the current code accepts any non-empty
  code as a placeholder).
