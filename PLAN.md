# Tavern Dialect Support Plan

> **Status:** active. Supersedes the dialect sections of
> `docs/bgs-protocol-versions.md` as the work list; that document remains
> the protocol reference. The historical milestone plan lives in
> `docs/plan.md` (M0-M20, complete).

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

Protocol facts and proof: `management/src/reverse-engineering/wow-classic/
bgs-dialects.md` and `management/scripts/extract_bgs_descriptors.py`.

## Current state matrix

| Surface | v1 game client | v2 game client | v2 desktop app |
| --- | --- | --- | --- |
| In-client login (`/client/login/external`) | done, live-verified | unverified (1.60.1 string present, 1.15.9 absent) | n/a (web only) |
| Web SRP (`/bnetserver/login/srp/`) | done | done server-side; wiring unverified | done |
| BGS logon (`Logon` method 1) | done | **missing** (wrong request shape) | **missing** (wrong request shape) |
| Logon completion push | done (`LogonResult`) | **missing** (sends dead `LogonResponse3`) | **missing** (sends dead `LogonResponse3`) |
| External challenge handoff | n/a | **missing** | **missing** |
| Credential verification | done (`VerifyWebCredentials` 7) | **missing** (`VerifyAuthToken` 2, no token mint/validate) | **missing** (same as v2 game client) |
| Account state | done (v1 methods 13/25/30/31/32) | **missing** (hash + v2 methods 1/101/201/203) | done (v1 hash `0x62DA0891`) |
| Realm list / join | done (`ProcessClientRequest`) | **missing** (`ProcessTask`) | n/a |
| Session service | n/a | n/a | partial (create/restore/destroy; listener push hash missing) |
| Queue pushes | done (methods 12/13) | partial (methods 2/3 wired; `OnExternalChallenge` 4 missing) | partial (same) |
| Friends / presence / whisper | logged only | logged only | logged only |

## A. Missing: v2 game client (P0)

### A1. v2 proto module

Add a v2 message set (new proto file or message group in
`crates/tavern-bgs/proto/bgs.proto`). Do not reuse the v1 `Variant`:

```protobuf
message LogonRequestV2 {
  uint32 title_id = 1;        // "WoW" FourCC 0x00576F57, not a string
  string platform = 2;
  string locale = 3;
  uint32 application_version = 4;
  LogonOptions logon_options = 10;
}

message LogonOptions {
  bytes auth_token = 1;
  string user_agent = 2;
  string device_id = 3;
  string email = 10;
  string phone_number = 11;
  string auth_platform = 12;
}

message VerifyAuthTokenRequest {
  bytes auth_token = 1;
}

message GenerateAuthTokenRequest {
  uint32 title_id = 1;
}

message GenerateAuthTokenResponse {
  bytes auth_token = 1;
}

message LogonCompleteNotification {
  uint32 error_code = 1;
  LogonRecord record = 2;
}

message LogonRecord {
  uint64 account_id = 1;
  repeated GameAccountHandleV2 game_account = 2;
  string battle_tag = 3;
  string geoip_country = 4;
  bytes session_key = 5;
  bool employee_only_mode = 6;
  string login_ticket = 7;
}

message GameAccountHandleV2 {
  uint64 id = 1;            // int64 varint, unlike v1 fixed32
  uint32 title_id = 2;        // varint, unlike v1 fixed32 program
  uint32 region = 3;
}

message ExternalChallengeNotification {
  string request_token = 1;
  string payload_type = 2;    // "web_auth_url"
  bytes payload = 3;          // login URL
}

message ProcessTaskRequest {
  repeated AttributeV2 attribute = 1;
  repeated AttributeV2 payload = 2;
}

message ProcessTaskResponse {
  repeated AttributeV2 result = 1;
}

message AttributeV2 {
  string name = 1;
  VariantV2 value = 2;
}

message VariantV2 {
  bool bool_value = 1;
  uint32 int_value = 2;
  double float_value = 3;
  string string_value = 4;
  bytes blob_value = 5;
  uint64 uint_value = 6;
}
```

Field numbers verified in the client descriptors (see the protocol
reference). `LogonRequest` field 1 is a varint in v2 and a string in v1;
a v1 decoder cannot read a v2 request and vice versa.

### A2. Service hashes

`crates/tavern-bgs/src/service_hash.rs`:

- Add `ACCOUNT_SERVICE_V2 = 0x22DC2464`
  (`bnet.protocol.account.v2.client.AccountService`).
- Add `GAME_UTILITIES_V2 = 0x5DBB51C2`
  (`bnet.protocol.game_utilities.v2.client.GameUtilities`).
- Add `SESSION_LISTENER_V2 = 0xBCA72135`
  (`bnet.protocol.session.v2.client.SessionListener`, desktop pushes).
- Remove the dead constants (verified by FNV-1a to hash descriptor names
  no examined client uses): `GAME_UTILITIES_SERVICE = 0xA64D6CAC`,
  `SESSION_SERVICE = 0x7E9859A3`, `SESSION_LISTENER = 0xBC27D188`.
- Add FNV-1a tests for the new hashes.
- Update the dispatcher match arms in `bin/bgs-server/src/main.rs`
  (lines 292-356): route `GAME_UTILITIES_V2` to the game-utilities
  handler and `ACCOUNT_SERVICE_V2` to the account handler.

### A3. External challenge handoff (v2 login flow)

1. Client sends `LogonRequestV2` (method 1) with `LogonOptions`.
2. Server answers `NoData` and pushes `OnExternalChallenge`
   (service `0x9DA8116B`, method 4) with
   `ExternalChallengeNotification{payload_type = "web_auth_url",
   payload = <tavern web login URL>}`.
3. The user logs in out of band (the browser leg; captures confirm
   `oauth.battle.net` in the real flow).
4. Client sends `VerifyAuthTokenRequest{auth_token}` (method 2).
5. Server validates the token and pushes `OnLogonComplete`
   (service `0x9DA8116B`, method 1) with `LogonCompleteNotification`
   and `LogonRecord`.

Implementation notes:

- Mint an `auth_token` per pending v2 logon and store it with the
  account (the v1 `service_tickets` table is the model; the v2 token is
  the `auth_token` bytes, not a UTF-8 ticket string).
- The web login flow (account server) must issue a token the client can
  submit back through BGS.
- Add the `OnExternalChallenge` listener method constant
  (`authentication_listener::ON_EXTERNAL_CHALLENGE = 4`).

### A4. Logon completion push

- Push `LogonCompleteNotification`/`LogonRecord` on the v2 listener
  (`0x9DA8116B`, method 1) for v2 dialects; keep `LogonResult` on
  `0x71240E35`/method 5 for v1.
- `LogonRecord.game_account` carries one `GameAccountHandleV2` per
  game account of the battle.net account.
- Delete the dead `LogonResponse3` message from `bgs.proto` and its
  serialization path in `bin/bgs-server/src/main.rs`.

### A5. ProcessTask realm carrier

`bin/bgs-server/src/game_utilities.rs`:

- Handle `ProcessTask` (method 1 on `0x5DBB51C2`): parse
  `ProcessTaskRequest`, find the `Command_*_v1` attribute (same command
  names as v1: `Command_RealmListTicketRequest_v1`,
  `Command_RealmListRequest_v1`, `Command_LastCharPlayedRequest_v1`,
  `Command_CharacterListRequest_v1`, `Command_RealmJoinRequest_v1`).
- Reuse the existing realm handlers; map results into
  `ProcessTaskResponse.result` as `AttributeV2` instead of
  `ClientResponse.attribute` as `Attribute`.
- Keep `ProcessClientRequest` for v1 clients.

### A6. realm_version()

`bin/bgs-server/src/game_utilities.rs:332`:

```rust
fn realm_version(build: Option<i32>) -> (u32, u32, u32, u32) {
    match build {
        Some(40618) => (1, 14, 0, 40618),
        Some(42032) => (1, 14, 1, 42032),
        Some(42597) => (1, 14, 2, 42597),
        Some(49821) => (1, 14, 3, 49821),
        Some(69722) => (1, 15, 9, 69722),
        Some(70009) | Some(70245) | Some(70291) => (1, 60, 1, build as u32),
        Some(70032) => (5, 5, 4, 70032),
        Some(b) => (1, 13, 2, b as u32), // v1 catch-all, log a warning
        None => (1, 13, 2, 31650),
}
```

Extend the tuple set as new supported builds land; the catch-all must
not silently serve v2 builds with a v1 tuple.

### A7. Protocol detection

`bin/bgs-server/src/main.rs:282-296`:

- Add `0x22DC2464` and `0x5DBB51C2` to the v2 detection set.
- Replace the `protocol_version: u8` field with a dialect enum
  (`V1Game`, `V2Game`, `V2Desktop`) so the session hash table and
  message types are selected per dialect, not per version number.
- Differentiators for `0xC02F8216`: a `SessionService` frame
  (`0x7B37D770`) or a WebSocket transport marks the desktop app; the
  account hash (`0x62DA0891` desktop, `0x22DC2464` game client)
  confirms.
- There is no `LogonRequest3` rule; both v2 dialects use the same
  message family.

### A8. v2 AccountService methods

`crates/tavern-bgs/src/method_id.rs` + `handle_account_service`
(`bin/bgs-server/src/main.rs:1381`):

- v2 method IDs: `GetSignedAccountState = 1`, `GetAccountInfo = 101`,
  `GetGameAccountInfo = 201`, `GetGameAccountRestriction = 203`.
- Per-dialect dispatch: v1 methods (13/25/30/31/32) on `0x62DA0891`
  stay; v2 methods on `0x22DC2464` get their own arms.

## B. Partial: v2 desktop app (P1)

Implemented: `AuthenticationService` dispatch (shared hash with the v2
game client), `SessionService` create/restore/destroy on `0x7B37D770`.

Missing:

- `SESSION_LISTENER_V2 = 0xBCA72135` (session push frames; see A2).
- The v2 logon path (A1-A4) is shared with the v2 game client; once
  those land, the desktop logon works over WebSocket.
- `LogonResponse3` removal (A4) also fixes the desktop push shape.
- Phoenix app-level RPCs (`PlayGameRequest`, `GetInstallInfosResponse`,
  ...) are out of scope until the desktop app becomes a first-class
  target.

Acceptance: a bna 2.50.6 desktop client logs in, receives
`LogonCompleteNotification`, creates a session, and receives session
pushes on `0xBCA72135`.

## C. Wrong implementations to fix

1. `LogonResponse3` in `bgs.proto` — dead message, matches no examined
   client (v2 game client or bna 2.50.6 desktop). Remove.
2. `Variant` in `bgs.proto` — v1 field numbers 2-10 only. Add
   `VariantV2` (numbers 1-6); do not reuse.
3. `LogonRequest` field 1 `string program` — wrong for v2 (`uint32
   title_id`). Keep for v1; add `LogonRequestV2`.
4. Dead service hashes `0xA64D6CAC`, `0x7E9859A3`, `0xBC27D188` —
   remove (A2).
5. `method_id.rs` comments on `GENERATE_TOKEN = 5` and
   `VERIFY_CREDENTIALS = 7` claim v2 uses 5 and 7; v2 uses 3
   (`GenerateAuthToken`) and 2 (`VerifyAuthToken`). The dispatcher
   hardcodes `| 2` and `| 3` instead of named constants. Add
   `VERIFY_AUTH_TOKEN = 2` and `GENERATE_AUTH_TOKEN = 3` and fix the
   comments.
6. `authentication_listener` lacks the v2 listener IDs
   (`OnLogonComplete = 1`, `OnLogonQueueUpdate = 2`, `OnLogonQueueEnd =
   3`, `OnExternalChallenge = 4`); `queue_push_params` hardcodes them.
   Add named constants.
7. `realm_version()` catch-all (A6).

## D. Cross-cutting (P2)

- Rename the `REALM_ADDRESS` constant in
  `bin/bgs-server/src/game_utilities.rs:44` (realm ID `0x01010100`) to
  `REALM_ID`; it collides with the `REALM_ADDRESS` environment variable
  (world host) read in `bin/bgs-server/src/main.rs:1908`.
- `Command_FetchBleepProxiesRequest_v1` -> `Param_BleepProxyList`
  (`JSONBleepProxyList`) is unhandled in the realm flow.
- Authenticator verification is hardcoded to `12345678`
  (`crates/tavern-account/src/client_login.rs`).

## E. WPP coordination (WowPacketParser, `wpp-patches` branch)

Not tavern code, but blocks client-side validation of the same builds:

- Register the five unregistered on-disk builds in
  `ClientVersionBuild.cs`: `1.14.4.51829`, `1.15.1.53181`,
  `1.15.9.69722`, `1.60.1.70245`, `5.5.4.70032` (plus cohorting in
  `GetOpcodeDefiningBuild` / `GetVersionDefiningBuild`).
- Binary-verify the 1.60.1 opcode table (`V1_60_1_69876`) against the
  live 70291 client; it is currently a guess and handlers fall back to
  `V12_0_0_65390`.
- Make `GetOpcodeDefiningBuild` fail clean for unregistered builds
  instead of silently returning `V3_3_5a_12340` (coordinate with
  TrinityCore; affects SQL generation).
- Push the `wpp-patches` branch; bring the branch `AGENTS.md` back to
  `master` on merge.

## F. The 1.14.x line (v1 dialect, method-level drift)

1.14.x is the **v1 dialect** across all five builds — `AuthenticationServer`
`0x0DECFC01` in 40618, 42032, 42597, 49821 and 51829. No new service hash
appears anywhere in the line: all 18 embedded services carry identical
hashes from 1.13.2 through 1.14.4. The drift is in **method sets**, and it
lands at two points only:

| Service | 1.13.2 | 1.14.0 – 1.14.3 | 1.14.4 |
| --- | --- | --- | --- |
| `AccountService` | 13, 15, 25, 26, 30–35, 37, 44 | 13, 25, 26, 30–35, 37, 44 | adds **45 `GetAccountInfo`**, **46 `GetAccountPlatformRestrictions`** |
| `AuthenticationServer` | 1–8 | 1–8 | drops 2–6 (keeps 1, 7, 8) |
| `AuthenticationClient` | 1, 2, 4, 5, 6, 10–14 | same | drops 1, 2, 6, 14 |
| `GameUtilities` | 1, 2, 3, 6–10 | drops 3, 9; adds 11, 12 | unchanged |
| `PresenceService` | 1–5, 7–9 | drops 5, 7 | unchanged |
| `Resources` | 1 | 1 | adds **2 `GetTitleIcons`** |

Source: `extract_bgs_descriptors.py` over the five Era binaries, diffed per
method. `LogonResult.client_id` (field 11) arrives in 1.14.0, not 1.14.4.

### F1. Implement `AccountService` 45/46 (1.14.4+)

`GetAccountInfo` (45) and `GetAccountPlatformRestrictions` (46) do not exist
before 1.14.4. Tavern's `handle_account_service` falls through to the
`_ => "unknown"` arm and returns an empty response. A 1.14.4 client that
calls either gets nothing. Implement both; extract the request/response
shapes from the 51829 descriptor first, since no earlier build has them.

### F2. Implement `Resources` 2 `GetTitleIcons` (1.14.4+)

Tavern currently logs `RESOURCES_V1` under "known v1 service (not
implemented)" and returns empty. `GetTitleIcons` only exists from 1.14.4, so
pre-1.14.4 clients never ask. Low risk: title-icon content handles can be
served empty if the realm list does not reference them.

### F3. Auth method removals are benign — document only

1.14.4 drops `GenerateSSOToken` (5), so tavern's session-restore handler is
unreachable for that build and restore must go through
Generate/VerifyWebCredentials (8/7). Nothing to remove; the handler simply
never fires. Already noted in `docs/bgs-protocol-versions.md`.

### F4. WPP: dedicated 1.14.2 and 1.14.3 opcode modules

WPP has only three 1.14 modules (`V1_14_0_40237`, `V1_14_1_40688`,
`V1_14_4_51146`) and instead maps Era builds onto **other games**:

- 1.14.2 (41858 – 42597) → `V2_5_3_41812` (TBC Classic)
- 1.14.3 (42770 – 49821) → `V2_5_4_42695` (WotLK Classic)

The management RE docs already hold verified, distinct tables for both
(`1.14.2/42597/opcode-space.md`, `1.14.3/49821/opcode-space.md`): base range
`0x32A → 0x32B → 0x32E`, `0x28FA` `0x009 → 0x009 → 0x008`, own jump tables.
So the borrow is an unverified assumption that existing evidence can
replace. Build `V1_14_2_42597` and `V1_14_3_49821` and repoint the mapping.

### F5. WPP: register 1.14.4.51829

Only 51146 and 51535 are registered; 51829 is on disk and unregistered. Add
it to `ClientVersionBuild.cs` and cohort it with `V1_14_4_51146`, then
verify 51829 against the 51146 table (1.14.4 grew several ranges — see
`1.14.4/51829/index.md`).

### F6. management RE: promote the 1.14.4 index

`1.14.4/51829/` holds one 300-line `index.md`; its four siblings each have a
`coverage-state.md`, `opcode-space.md` and `file-formats-map.md`. Split the
index into that structure so 1.14.4 matches the rest of the line.

## Verification

Per-dialect acceptance, in order:

1. **Synthetic client** (`docs/testing.md`): extend the regression
   harness with the v2 game-client flow (A1-A8) and the desktop flow
   (B). Each step asserts the exact frame bytes.
2. **Real 1.13.2 client** (`docs/client-testing.md`): unchanged
   baseline; must keep passing (no v1 regression).
3. **Real 1.60.1 (Forever) client**: full login -> realm list ->
   realm join handoff over raw TCP 1119. Capture per
   `docs/client-testing.md` section 4; verify the post-TLS banner and
   the v2 logon frames against the binary-derived shapes.
4. **Real 1.15.9 client**: first v2 build; confirms the dialect
   boundary at 1.15.9.69722.
5. **Real bna 2.50.6 desktop client**: logon + session flow over
   WebSocket.

## Out of scope

- The world/game server (tavern stops at the realm-join handoff).
- TACT/CDN and patch delivery.
- Retail 2.4.3/3.3.5a 256-bit realm SRP6.
- Phoenix app-level RPCs until the desktop app is a first-class target.
