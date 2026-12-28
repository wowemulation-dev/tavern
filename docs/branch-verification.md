# Branch RE Verification (2026-12-26)

**Scope:** every client-protocol change on `feature/bgs-v2-dialect` (46 commits
against `main` at `6f91586`), verified against client descriptor extraction,
plus a per-branch service coverage check of the four live wine-prefix installs
(`_classic_`, `_classic_era_`, `_anniversary_`, `_forever_`).

**Result:** all branch-added protocol tables verify against the client
descriptors. One branch claim was wrong and is corrected here: **2.5.6.71321
(`_anniversary_`) is a v2 client, not v1** (finding F1). The remaining
findings are pre-existing or intentional model deltas.

Reproduce: `cd load-test && uv run python ../dev/verify_bgs_protos.py`
(expects `protoc` and the protobuf-decompiler output directory; override with
`PROTOBUF_DECOMPILER_OUTPUT` / `PROTOBUF_INCLUDE`).

## Method

1. Extract `FileDescriptorProto` blobs from the four live installs with
   `protobuf-decompiler` (libprotobuf 6.30.1) and merge with the 28 existing
   per-build outputs under `protobuf-decompiler/output/`:
  - live installs: `_classic_era_/WowClassic.exe` 1.15.9.71313 (121 protos),
    `_anniversary_/WowClassic.exe` 2.5.6.71321 (121 protos),
    `_classic_/WowClassic.exe` 5.5.4.71317 (124 protos),
    `_forever_/Wow.exe` 1.60.1.71619 (137 protos)
  - the 71619 re-extraction from the installed binary matches the recorded
    `output/1.60.1.71619.windows-win64/` tree byte-for-byte except the
    source-name line in each file header (137 × 2 lines)
  - desktop family: `battle.net-16125` (bna 2.50.6, 32 services)
2. Compile every build's `bgs/**/*.proto` tree and
   `crates/tavern-bgs/proto/bgs.proto` with `protoc` (libprotoc 37.1) to a
   `FileDescriptorSet`.
3. Compare: descriptor-name FNV-1a hashes, rpc names and method ids,
   message field numbers/labels/types/oneof membership, per-build method
   sets, realm version tuples, dialect markers, service coverage.

Live-install hashes (SHA-256, read 2026-12-26):

| Branch dir | Build | Executable | SHA-256 |
| --- | --- | --- | --- |
| `_classic_era_` | 1.15.9.71313 | `WowClassic.exe` | `948493c35ed2636f5fdb7b09517ba875ffc1b93da294903946b73b291b064b00` |
| `_anniversary_` | 2.5.6.71321 | `WowClassic.exe` | `c13133660e95283011e057f74f75d8c14f4f85a3505eed364b1a2313c7f1a63e` |
| `_classic_` | 5.5.4.71317 | `WowClassic.exe` | `007a9762356bee003cf08568be4cc90cba7c3c38272c0cd3eb26ee5a439d41ac` |
| `_forever_` | 1.60.1.71619 | `Wow.exe` | `5cda28855d7bed2f5668f3b40e2c201aa4a725b764b2f3f16189a2316c9fcb59` |

## Coverage limits

The checks cover the 32 game builds with a decompiler output tree plus the
desktop trees (bna 2.50.6.16125, the live Wine-prefix bna 2.54.2.18141, and
the bna-core-framework copy). Builds without extracted descriptors are not
covered; examples:
1.13.0/1.13.1, 1.15.4-1.15.7, 2.5.4/2.5.5, 3.4.4/3.4.5, 4.4.0/4.4.1, and
1.60.1 builds other than 70009/70170/70245/70707/71619.

## 1. Service hashes

All **33** named constants in `crates/tavern-bgs/src/service_hash.rs` verify:
`fnv1a_32(descriptor_name)` equals the constant and the service exists in the
examined clients. The two aliases (`CONNECTION_SERVICE`, `ACCOUNT_SERVICE`)
reuse a verified value. The six constants removed in this branch
(`0x7F55071D`, `0x55776BBA`, `0xA64D6CAC`, `0x98F9BD46`, `0x7E9859A3`,
`0xBC27D188`) match no service in any examined client or the bna routing
table.

Shared-hash note: `0x65446991` (ConnectionService), `0xECBE75BA` (Resources),
`0x94B94786`/`0x2B34597B` (ClubMembership) are the same descriptor in every
dialect; `0x62DA0891` is the v1 AccountService **and** the desktop bna
AccountService, not the v2 game-client AccountService (`0x22DC2464`), which
is routed separately.

## 2. Method IDs

All branch-added constants in `method_id.rs` match a client rpc by name and
id: v2 AuthenticationService 1/2/3, AuthenticationListener 1/2/3/4, v2
AccountService 1/99/101/103-108/201/203, Resources 1/2, SessionService 1-6,
SessionListener 1/2/4/5/6, GameUtilities 1/3/9/10/11/12 (v1) and 1/2 (v2).
68 constants total: 65 exact matches, 2 name aliases (`GENERATE_TOKEN` ->
`GenerateSSOToken`, `VERIFY_CREDENTIALS` -> `VerifyWebCredentials`), 1 known
pre-existing gap (F2).

Per-build method sets from the descriptors confirm the documented drift:

| Claim | Verified |
| --- | --- |
| v1 AuthenticationServer 1..8 in 1.13.2-1.14.3; 1.14.4+ drops 2-6 (keeps 1,7,8) | 22 v1 builds |
| v1 AuthenticationClient 1.14.4+ keeps 4,5,10,11,12,13 (drops 1,2,6,14) | 22 v1 builds |
| v1 GameUtilities 1.14.0+ drops 3,9 and adds 11,12 | all v1 builds >= 1.14.0 |
| v1 AccountService 15 in 1.13.2-1.14.3 only; 45/46 from 1.14.4 | 22 v1 builds |
| Resources GetTitleIcons (2) from 1.14.4; 1.13.2-1.14.3 have 1 only | 22 v1 builds |
| v2 AccountService 99 exists only in 1.60.1.70245/70707/71619 | 10 v2 game builds |
| v2 GameUtilities has exactly 2 methods (ProcessTask 1, GetAllValuesForAttribute 2) | all v2 game builds |
| v2 FriendsService labels (4 methods) + FriendsListener 3 methods from 70245+ | 70245/70707/71619 |
| LogonRequest phone_number=16 from 1.14.0, auth_platform=17 from 1.14.4, no field 18 anywhere | all 32 game builds |

## 3. Message shapes

The branch changes 104 messages vs `main`: 98 added (the v2 message family,
AccountService 99/103-108, desktop SessionService, GetTitleIcons, queue
types) and 6 changed (`CreateSessionRequest`, `GameSessionInfo`,
`GetGameTimeRemainingInfoResponse`, `LogonRequest`, `SessionId`,
`SessionVariables`).

- **100 of 104** match at least one client build exactly on field number,
  label, type, and oneof membership, including every newly added message.
- **4 have documented deltas** (field numbers and wire types still agree;
  no incompatible change):
  - `GameSessionInfo` (changed): omits deprecated `start_time = 3`; fields
    4-11 match 1.14.4+ clients (1.13.2-1.14.3 carry 3-9 only).
  - `GameTimeRemainingInfo` (added): omits deprecated
    `seconds_remaining_until_kick = 4`; fields 1-3 match all builds.
  - `IgrId` (added): omits deprecated `game_account = 1`; oneof
    `external_id = 2`, `uuid = 3` matches 1.14.0+ clients.
  - `LogonOptions` (added): `email = 10` and `phone_number = 11` are in a
    client `oneof additional_id`; tavern models them as plain optionals (same
    numbers, types, and wire).
- `AccountInfoV2` matches 1.15.9.69722 through 5.5.4 and 2.5.6; 1.60.1.70245
  through 71619 add field 15 `age_verification` (`AgeVerification`), left
  unmodelled by design (PLAN §A4).
- The messages removed in this branch (`LogonResponse3`, `SessionOptions`,
  `UpdateSessionRequest`) appear in no client build.
- The v1 response messages reused for v2 (`GetSignedAccountStateResponse`,
  `GetAuthorizedDataResponse`) are field-identical in v1 and v2 clients; the
  v1/v2 **request** shapes differ (v1 `account = 1` / `entity_id, tag,
  privileged_network` vs v2 empty / `tag = 1`) and Tavern does not decode
  them.

## 4. Realm tuples

`realm_version()` has 32 entries; all 32 match the client's own version
string (decompiler output directory names, and the four live installs'
version strings read from the binaries): 1.13.2-1.15.9, 1.60.1.70009-71619,
2.5.3/2.5.6, 3.4.3, 4.4.2, 5.5.3/5.5.4. No build in the table lacks a
decompiler tree, and no decompiler tree is absent from the table.

## 5. Dialect boundary — finding F1

Across the 32 game builds the descriptor marker is unambiguous:

- **22 v1 builds** (`0x0DECFC01` AuthenticationServer present, no
  `0xC02F8216`): 1.13.2-1.15.8, 2.5.3.42328, 3.4.3.53788, 4.4.2.60895,
  5.5.3.66290.
- **10 v2 game builds + 2 desktop** (`0xC02F8216`, no `0x0DECFC01`):
  1.15.9.69722/71313, 1.60.1.70009/70170/70245/70707/71619,
  **2.5.6.71321**, 5.5.4.70032/71317, bna 2.50.6.

**F1: 2.5.6.71321 (`_anniversary_`) is a v2 client.** Its descriptors carry
the full v2 game-client service set (AuthenticationService `0xC02F8216`,
AuthenticationListener `0x9DA8116B`, AccountService `0x22DC2464`,
GameUtilities `0x5DBB51C2`) and no v1 auth service. `CHANGELOG.md` called it
"BC Anniversary, v1" and the `realm_version` comment placed it in the v1
block; both are corrected, and the `realm_version` test now asserts
`Dialect::V2Game` for 71321. 2.5.3 is v1; 2.5.4/2.5.5 have no extracted
descriptors and stay unverified. Runtime dialect detection is unchanged
(hash-based — a 2.5.6 client sets `Dialect::V2Game` on its auth hash).

## 6. Per-branch service coverage

All four live branches expose the same 18 services (1.15.9.71313,
2.5.6.71321, 5.5.4.71317 are identical service/method sets; 1.60.1.71619
adds AccountService 99, FriendsService labels +4, FriendsListener +3). All
18 have a constant in `service_hash.rs`.

Status refreshed 2026-12-26 after PLAN §E1-E7: all 50 BGS services
(46 descriptor-backed + 4 binary-only) have a constant and a handler or
push sender (provider-less desktop surfaces stay empty-state).

| Service (hash) | Methods | Tavern status |
| --- | --- | --- |
| ConnectionService `0x65446991` | 7 | implemented (Connect, Bind, Echo, KeepAlive, Encrypt, RequestDisconnect; ForceDisconnect push) |
| AuthenticationService v2 `0xC02F8216` | 3 | implemented (Logon, VerifyAuthToken, GenerateAuthToken) |
| AuthenticationListener v2 `0x9DA8116B` | 4 | server pushes implemented |
| GameUtilities v2 `0x5DBB51C2` | 2 | implemented (ProcessTask, GetAllValuesForAttribute) |
| AccountService v2 `0x22DC2464` | 10/11 | implemented (all in 71313/71321/71317; 99 added in 71619) |
| Resources `0xECBE75BA` | 2 | implemented (GetTitleIcons empty list; GetContentHandle empty handle) |
| ClubMembershipService `0x94B94786` | 7 | implemented (in-memory membership state/settings/mentions) |
| ClubMembershipListener `0x2B34597B` | 8 | implemented (push sender; inbound ignored) |
| FriendsService v2 `0x5869BE8C` | 14 (18) | implemented (in-memory; invitation/friend/label methods) |
| FriendsListener v2 `0xDBC01A89` | 7 (10) | implemented (push sender) |
| PresenceService v2 `0x138D200C` | 4 | implemented (in-memory fields + subscriptions) |
| PresenceListener v2 `0xF4729709` | 2 | implemented (push sender) |
| WhisperService v2 `0xFEE1AA14` | 7 | implemented (in-memory history + view markers) |
| WhisperListener v2 `0x62615E21` | 6 | implemented (push sender) |
| NotificationService v2 `0xF8E1EB98` | 1 | implemented (SendNotification -> target listener) |
| BlockListService `0x8E8F5FB0` | 7 | implemented (in-memory persistent + session blocks) |
| BlockListListener `0xB5DD8A75` | 2 | implemented (push sender) |
| ReportService v3 `0xC341E463` | 1 | implemented (decode/log/NoData) |
| ReportService v1/v2-legacy, UserManager, Presence v1 | 2/1/7-8 | implemented in PLAN §E3 |
| Desktop-only (`channel v2` x4, `sns` x2, `voice`, `recent_players` x2, `diag`, `publication`, `notification_listener`) | 23/11/3/4/4/1/2/5/2/3/1/1 | implemented (channel/club in-memory; others empty-state/acknowledgements) |

Gaps found by the coverage check:

**Live desktop app / agent extraction (WINE prefix, 2026-12-26).** The live
wine-prefix desktop app is bna **2.54.2.18141** (`Battle.net.18141/
battle.net.dll`, SHA-256 `7ad883816f6d210ebcd124f5c10183d8c73561960c76a98b237c0f36df8b86fa`,
plus `Battle.net Helper.dll`, `8182cd1f22966ef942027c5ed76a7f37c5a3ac8cf7d2feee43665e6867940c0b`);
the live agent is **2.42.2.9922** (`Agent/Agent.9922/Agent.exe`, SHA-256
`0f08c8e92bb8dac9b672c51c31e9fb66cf187db8bf44a8b1aab4cd03e7f76981`, plus
`AgentHelper.exe`, `783c3b64367145102391ecf853ea68d689fb9bb17eeb57e0f5d6a07bd8b634c0`).
Descriptors extracted to `protobuf-decompiler/output/`: `battle.net-18141`
(171 protos, from `battle.net.dll`), `battle.net-helper-18141` (32, from
`Battle.net Helper.dll`), `agent-9922-windows-win64` (39, from `Agent.exe`),
`agenthelper-9922-windows-win64` (5, from `AgentHelper.exe`). The
live bna's BGS schema is **identical** to 2.50.6.16125 (32 services, 610
messages, no method changes), so the desktop coverage list below applies
unchanged. The live agent differs from 2.39.4.9464 only in extraction shape
(`VersionFetch` split into `VersionFetchCommon`/`Failure`/`Heartbeat`/
`Recovery`, added `tact/OrphanedFileDeletion.proto`, dropped two telemetry
extension protos).

- **No missing service constant in the four live branches.**
- **v1 game builds**: `bnet.protocol.report.v2.ReportService` `0x3A4218FB`
  (1 method, SubmitReport) exists in all 22 v1 builds. **Fixed in PLAN §E1**:
  constant `REPORT_SERVICE_V2_LEGACY` added and routed to the known-v1 arm;
  implemented in PLAN §E3 (decode/log/NoData).
- **Desktop bna 2.50.6**: 12 desktop-only services had no Tavern constant —
  `bnet.protocol.channel.v2.ChannelService` `0x798D39D1` (23 methods),
  `ChannelListener` `0x1AE52686` (11), `channel.v2.membership.
  ChannelMembershipService` `0x7E525E99` (3), `ChannelMembershipListener`
  `0x018007BE` (4), `sns.v2.SocialNetworkService` `0x4D9BC79B` (4),
  `SocialNetworkListener` `0x4E04F430` (1), `voice.v3.VoiceService`
  `0x4FBC6B97` (2), `recent_players.v1.RecentPlayersService` `0xDD1CE7C2`
  (5), `RecentPlayersListener` `0xC20832AF` (2), `diag.DiagService`
  `0xB96F5297` (3), `publication.v2.PublicationListener` `0x9E8758D9` (1),
  `notification.v2.NotificationListener` `0x2362BECD` (1). **Fixed in PLAN
  §E1**: all 12 constants and the known-desktop arm were added; all are
  implemented in PLAN §E3/E4.
- Method-level gaps inside implemented services are closed in PLAN §E3
  item 5 (ConnectionService Bind/Encrypt, Resources GetContentHandle, v1
  AccountService Subscribe/Unsubscribe explicit NoData arms).

All 46 descriptor-backed BGS services have a handler or push sender;
remaining E4 work is behavioral depth plus the postponed capture-dependent
items in PLAN §A/D2. REA analysis of bna 2.50.6/2.54.2 also found four
service-only proto declarations that the descriptor extraction omits
(ClubService, ClubListener, notification v1 NotificationService/Listener):
actual total 50 services. Their constants, method-id tables, and dispatch
arms are registered; legacy notification v1 SendNotification/
OnNotificationReceived and the proven ClubService/ClubListener bindings
are implemented (verifier reports 50 services: 50 implemented, 0
known-not-implemented; three ClubService and three legacy notification v1
method bindings remain intentionally unproven).

## 7. Findings ledger

| ID | Finding | Status |
| --- | --- | --- |
| F1 | 2.5.6.71321 is v2, not v1 | fixed in this pass (docs, comments, test) |
| F2 | `authentication.LOGON_UPDATE = 10` is not an AuthenticationServer rpc; the client's id 10 is `AuthenticationClient.OnLogonUpdate` (listener) | pre-existing on `main`; dead no-op arm, not a branch change |
| F3 | `LogonOptions` email/phone_number are a client `oneof additional_id`; tavern has plain optionals | wire-compatible; optional tightening |
| F4 | `GameSessionInfo`, `GameTimeRemainingInfo`, `IgrId` omit client deprecated fields | intentional; documented in `bgs.proto` |
| F5 | `AccountInfoV2` omits `age_verification` (15) added in 1.60.1.70245+ | documented in PLAN §A4 (field left unset) |
| F6 | `LogonQueueUpdateRequest` client fields are `required`, tavern has `optional` | pre-existing on `main`; wire-compatible for decoding |
| F7 | `docs/bgs-protocol-versions.md` "Implementation status (2026-12-26)" still describes the pre-fix gaps | fixed in this pass (implementation status refreshed after §E7) |
| F8 | Pre-existing message diffs (ErrorInfo, ObjectAddress, AccountLevelInfo, AccountState, GetAccountStateResponse, GetGameAccountStateResponse, PrivacyInfo) | pre-existing on `main`, untouched by the branch |

## 8. Changes not verifiable from client descriptors

These branch commits are server/account/tooling changes; they are covered by
the `docs/testing.md` full run (2026-12-26) rather than client RE:

- `66d8fdc` v2 auth token model (challenge/cached), `e2379bb` web-login token
  binding, `dbb07de` battle tag + v2 session row at logon, `31209f3` AccountInfo
  population, `a344b06` email-verification ticket session-gate fix,
  `bee23dd` load-test seed repair, `291290c` synthetic client flows.
- Dependency/CI/tooling commits (`cee2d83`, `18b4421`, `5646956`, `3645c2d`,
  `17f863d`, `e96d2aa`, `f4d75e3`, `8517a51`, `74bdf30`, `ecdc7ce`).
- Documentation commits (`ac76cc1`, `d38076e`, `b76a685`, `e3eb912`,
  `dfd2caa`, `fe16562`, `e7c0f8b`, `e473c78`, `9f9850d`, `660eb0e`,
  `4f3bcf4`, `cea2094`, `f8764bc`, `4abde57`, `2252b15`, `386a289`,
  `1cd2dd8`, `7947cd0`).

## 9. Recent test-run evidence (same day)

The full `docs/testing.md` run on 2026-12-26 passed: 27 migrations, seed, all
servers, browser SRP login (in-app browser, 5 pages, zero console errors),
OAuth, all seven BGS client flows (v1 logon/full/character, v2 logon/full,
desktop, desktoprestore), enforcement (banned/suspended/no-time),
authenticator, queue, 200-client burst, fuzz 200/200, SRP oracle, and the
full gate suite (112 tests x2 configs, fmt, clippy, deny, doc, ruff, mado).
It found and fixed `a344b06` (email ticket) and `bee23dd` (load-test seed).

## 10. E7 binary-only services and G0 audit (2026-12-26)

REA analysis of bna 2.50.6 Windows (`battle.net.dll`, SHA-256
`4f4b3d5349cd398a21785d82928112ee43caf729a36cff43168cccb6a5234700`), bna
2.54.2 Windows (`7ad883816f6d210ebcd124f5c10183d8c73561960c76a98b237c0f36df8b86fa`),
and macOS `battle.net-core` 2.50.6 (SHA-256
`66efaa155cce6757f7a7262db12b962fe5358655443023c9a5ed59394a53fecf`)
found four descriptor-omitted services: ClubService `0xE273DE0E` (56
methods), ClubListener `0x80909D73` (21), notification v1
NotificationService `0x0CBE3C43` (4), and NotificationListener `0xE1CB2EA8`
(1). Total BGS services are **50**; G6 bna registers **36 services / 251
methods**. Tavern implements 53/56 ClubService bindings (50 Windows + 3
macOS getters), 19/21 ClubListener pushes (OnUnsubscribe and
OnStreamUnreadIndicator are defined but never emitted), and legacy
SendNotification/OnNotificationReceived. The three unproven ClubService
bindings (AddMember 0x1d, GetInvitation 0x36, SetMessagePinned 0x99) and
legacy Subscribe/Unsubscribe/Publish (6/7/8) stay ignored with warnings;
server tests assert they return no fabricated replies.

G0 (1.13.2.31650, `Wow.dump.exe`) was resolved by bounded disassembly and
string analysis (no full Ghidra import): the 1.13.2 client carries social
service wrappers (`wowbattlenet::auroraclubs`, `aurorafriendscache`,
`aurorapresencecache`, `auroranotifications`) that hash the
package-qualified 1.13.2 service names (`bgs.protocol.*`, e.g. ClubService
`0xCBEDD5C7`, ClubListener `0x40BE3344`, NotificationService `0x53C8C253`,
NotificationListener `0xC1490E58`) and send requests over the
**world/game connection** opcode `0x36f4` (`auroradispatcher` callback
`0x1412b5ad0` -> `SendGamePacket` `0x14082dc70`, world manager
`DAT_14261e7c0`) with framing `u16 0x36f4, u64 (hash << 32 | method key),
u64 0, u32 token, u32 payload_size, payload`. They do not travel on the
BGS logon connection. Tavern stops at the realm-join handoff, so these G0
hashes are out of BGS-server scope; no G0 aliases or push hashes are
added. `service_hash.rs` pins the G0 hashes next to the descriptor_name
BGS constants.

Verifier state: 35 descriptor builds, 779 Tavern messages, 779 exact matches
(0 non-exact), 650/650 message coverage, 50/50 services dispatched, 0
failures. `cargo nextest` count is 144 (including the negative-binding
assertions, G0-hash test, shared friends graph test, and presence
BatchSubscribe initial-snapshot tests).
