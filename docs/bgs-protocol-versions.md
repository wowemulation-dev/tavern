# BGS Protocol Version Support

> **Status:** (updated 2026-12-26) the v1 dialect is implemented and verified
> against a live 1.13.2 client. 1.14.x through 1.15.8 and 5.5.3 speak the same
> dialect but are untested end to end. Known v1 method drift is listed under
> [v1 method deltas](#v1-method-deltas). The v2 **game client** dialect
> (1.15.9, 1.60.1, 5.5.4) and the v2 **desktop app** dialect have
> descriptor-based implementations (46 descriptor-backed BGS services plus
> 4 binary-only services = 50; 650/650 BGS messages modeled,
> `dev/verify_bgs_protos.py` 0 failures) but remain capture-unverified;
> remaining capture-dependent items are in [`PLAN.md`](../PLAN.md) §A/D2.
> Per-generation service/message coverage is in
> [`bgs-service-map.md`](bgs-service-map.md); binary-only services in
> `PLAN.md` §E7.
>
> Protocol facts and proof: `management/src/reverse-engineering/
> wow-classic/bgs-dialects.md`, `v2-capture-run.md`, and the canonical
> per-build schemas in `protobuf-decompiler/output/<build>/bgs/low/pb/client/`.
> Desktop schemas come from `management/src/reverse-engineering/battle.net/
> bna/2.50.6/16125/proto/`. Everything below is a summary. The full
> per-generation service matrix is in
> [`bgs-service-map.md`](bgs-service-map.md).

## Three dialects, not two

The boundary is not "1.13/1.14 versus 2.x". It is:

| Dialect | Clients | Auth service hash | Transport |
| --- | --- | --- | --- |
| v1 game client | 1.13.0 – 1.15.8, 2.5.3, 3.4.3, 4.4.2, 5.5.3 | `0x0DECFC01` | WoW banner + Aurora frames |
| v2 game client | 1.15.9+, 1.60.1.x, 2.5.6+, 5.5.4+ | `0xC02F8216` | same raw TCP/TLS 1119, post-TLS framing unverified |
| v2 desktop app (Phoenix) | Battle.net Agent/desktop | `0xC02F8216` | WebSocket |

The v2 game client set starts at 1.15.9.69722, 1.60.1.70009, 2.5.6.71321, and
5.5.4.70032. 1.14.x and 1.15.0–1.15.8 are **v1** clients; 2.5.3 is v1, and
the 2.5.x line is v2 by 2.5.6 (descriptors extracted 2026-12-26; 2.5.4/2.5.5
not extracted). Tavern's older
"v2" code was built from the desktop app's routing table (bna 2.50.6); it
therefore shared the right auth service hash with v2 game clients by accident
but had the wrong messages, account hash, game-utilities hash, and realm RPC.

## Service hashes

### v1 game client

| Service | Descriptor name | Hash |
| --- | --- | --- |
| ConnectionService | `bnet.protocol.connection.ConnectionService` | `0x65446991` |
| AuthenticationServer | `bnet.protocol.authentication.AuthenticationServer` | `0x0DECFC01` |
| AuthenticationClient | `bnet.protocol.authentication.AuthenticationClient` | `0x71240E35` |
| GameUtilities | `bnet.protocol.game_utilities.GameUtilities` | `0x3FC1274D` |
| AccountService | `bnet.protocol.account.AccountService` | `0x62DA0891` |
| AccountNotify | `bnet.protocol.account.AccountNotify` | `0x54DFDA17` |
| ChallengeNotify | `bnet.protocol.challenge.ChallengeNotify` | `0xBBDA171F` |

### v2 game client

| Service | Descriptor name | Hash |
| --- | --- | --- |
| AuthenticationService | `bnet.protocol.authentication.v2.client.AuthenticationService` | `0xC02F8216` |
| AuthenticationListener | `bnet.protocol.authentication.v2.client.AuthenticationListener` | `0x9DA8116B` |
| GameUtilities | `bnet.protocol.game_utilities.v2.client.GameUtilities` | `0x5DBB51C2` |
| AccountService | `bnet.protocol.account.v2.client.AccountService` | `0x22DC2464` |
| FriendsService | `bnet.protocol.friends.v2.client.FriendsService` | `0x5869BE8C` |
| FriendsListener | `bnet.protocol.friends.v2.client.FriendsListener` | `0xDBC01A89` |
| PresenceService | `bnet.protocol.presence.v2.client.PresenceService` | `0x138D200C` |
| PresenceListener | `bnet.protocol.presence.v2.client.PresenceListener` | `0xF4729709` |
| WhisperService | `bnet.protocol.whisper.v2.client.WhisperService` | `0xFEE1AA14` |
| WhisperListener | `bnet.protocol.whisper.v2.client.WhisperListener` | `0x62615E21` |
| NotificationService | `bnet.protocol.notification.v2.client.NotificationService` | `0xF8E1EB98` |
| BlockListService | `bnet.protocol.block_list.v1.client.BlockListService` | `0x8E8F5FB0` |
| BlockListListener | `bnet.protocol.block_list.v1.client.BlockListListener` | `0xB5DD8A75` |
| ReportService | `bnet.protocol.report.v3.client.ReportService` | `0xC341E463` |
| Resources | `bnet.protocol.resources.Resources` | `0xECBE75BA` |
| ConnectionService | `bnet.protocol.connection.ConnectionService` | `0x65446991` |

### Desktop app (Phoenix)

| Service | Descriptor name | Hash |
| --- | --- | --- |
| AuthenticationService | `bnet.protocol.authentication.v2.client.AuthenticationService` | `0xC02F8216` |
| AuthenticationListener | `bnet.protocol.authentication.v2.client.AuthenticationListener` | `0x9DA8116B` |
| AccountService | `bnet.protocol.account.AccountService` | `0x62DA0891` |
| AccountListener | `bnet.protocol.account.AccountNotify` | `0x54DFDA17` |
| SessionService | `bnet.protocol.session.v2.client.SessionService` | `0x7B37D770` |
| SessionListener | `bnet.protocol.session.v2.client.SessionListener` | `0xBCA72135` |

Verified against the bna 2.50.6 routing table
(`management/src/reverse-engineering/battle.net/bna/2.50.6/16125/
specification/bgs-service-routing.md`). The desktop app shares the
v2.client authentication family with the v2 game clients; it differs
in the session services, the account hash (v1, not v2.client), the
WebSocket transport, and the Phoenix app-level RPCs.

`0xA64D6CAC` (`...game_utilities.GameUtilitiesService`),
`0x7E9859A3` / `0xBC27D188` (`bnet.protocol.session.v2.*` without the
`.client` segment), and `0x7F55071D` / `0x55776BBA` / `0x98F9BD46`
(`bnet.protocol.authentication.AuthenticationService` /
`.AuthenticationListener` / `bnet.protocol.account.AccountListener`)
match no service in the examined clients or the bna 2.50.6 routing
table. They are dead constants; remove them from `service_hash.rs` (see
`PLAN.md` §A6).

## Method IDs

### v1 AuthenticationServer (verified in 1.13.2)

| Function | ID | 1.14.4+ |
| --- | --- | --- |
| Logon | 1 | kept |
| ModuleNotify | 2 | removed |
| ModuleMessage | 3 | removed |
| SelectGameAccount_DEPRECATED | 4 | removed |
| GenerateSSOToken | 5 | removed |
| SelectGameAccount | 6 | removed (never dispatched by the client) |
| VerifyWebCredentials | 7 | kept |
| GenerateWebCredentials | 8 | kept |

The 1.14.4+ removals are benign for Tavern: the client simply stops
dispatching those ids, so the corresponding handler arms never fire on
those builds — no handler removal is needed. `GenerateSSOToken` (5) is
the notable one: 1.13.x-1.14.3 session restore uses it, while 1.14.4+
restores through `VerifyWebCredentials` (7) / `GenerateWebCredentials`
(8), both kept. The same removal set applies to 1.15.0-1.15.8 and
3.4.3/4.4.2/5.5.3 (descriptor-verified in the per-build
`account_service.proto`/`authentication_service.proto` outputs).

### v1 AuthenticationClient (verified in 1.13.2)

| Function | ID | 1.14.4+ |
| --- | --- | --- |
| OnModuleLoad | 1 | removed |
| OnModuleMessage | 2 | removed |
| OnServerStateChange | 4 | kept |
| OnLogonComplete | 5 | kept |
| OnMemModuleLoad | 6 | removed |
| OnLogonUpdate | 10 | kept |
| OnVersionInfoUpdated | 11 | kept |
| OnLogonQueueUpdate | 12 | kept |
| OnLogonQueueEnd | 13 | kept |
| OnGameAccountSelected | 14 | removed |

### v1 GameUtilities (verified in 1.13.2 and 1.14.0)

| Function | ID | Notes |
| --- | --- | --- |
| ProcessClientRequest | 1 | realm list / join carrier in v1 |
| PresenceChannelCreated | 2 | |
| GetPlayerVariables | 3 | removed in 1.14.0 |
| ProcessServerRequest | 6 | |
| OnGameAccountOnline | 7 | |
| OnGameAccountOffline | 8 | |
| GetAchievementsFile | 9 | removed in 1.14.0 |
| GetAllValuesForAttribute | 10 | present in all listed v1 builds |
| RegisterUtilities | 11 | added in 1.14.0; returns `client_id = 1` |
| UnregisterUtilities | 12 | added in 1.14.0; empty request |

### v1 AccountService (verified in 1.13.2 and 1.14.4)

`1.13.2` dispatches 13 ResolveAccount, 15 IsIgrAddress, 25 Subscribe,
26 Unsubscribe, 30 GetAccountState, 31 GetGameAccountState, 32 GetLicenses,
33 GetGameTimeRemainingInfo, 34 GetGameSessionInfo, 35 GetCAISInfo,
37 GetAuthorizedData, 44 GetSignedAccountState. `1.14.0` drops 15. `1.14.4`
adds 45 GetAccountInfo and 46 GetAccountPlatformRestrictions; the same
method set is present in 1.15.0–1.15.3, 1.15.8, and 3.4.3/4.4.2/5.5.3
(descriptor-verified; 1.15.4–1.15.6 descriptors are not extracted), while
2.5.3 and earlier 1.14.x builds keep the pre-1.14.4 set.

The v1 response wrappers are `GetGameSessionInfoResponse { session_info = 2 }`
and `GetGameTimeRemainingInfoResponse { game_time_remaining_info = 1 }`
(where the nested `GameTimeRemainingInfo` holds `minutes_remaining = 1`,
`parental_daily_minutes_remaining = 2`, `parental_weekly_minutes_remaining = 3`).
`LogonRequest` adds `phone_number = 16` in 1.14.0 and
`auth_platform = 17` in 1.14.4; no checked descriptor has field 18.

### v1 Resources (verified in 1.13.2 and 1.14.4)

`1` GetContentHandle exists in all v1 builds. `1.14.4` adds
`2` GetTitleIcons.

### v2 game client (verified in 1.15.9.69722 and 1.60.1.70245)

| Service | Method | ID | Notes |
| --- | --- | --- | --- |
| AuthenticationService | Logon | 1 | |
| AuthenticationService | VerifyAuthToken | 2 | |
| AuthenticationService | GenerateAuthToken | 3 | |
| AuthenticationListener | OnLogonComplete | 1 | |
| AuthenticationListener | OnLogonQueueUpdate | 2 | body is `LogonQueueUpdateNotification` |
| AuthenticationListener | OnLogonQueueEnd | 3 | returns `NoData` |
| AuthenticationListener | OnExternalChallenge | 4 | |
| GameUtilities | ProcessTask | 1 | realm carrier in v2 |
| GameUtilities | GetAllValuesForAttribute | 2 | |
| AccountService | GetSignedAccountState | 1 | |
| AccountService | GetAuthorizedData | 99 | 1.60.1.70245+ only |
| AccountService | GetAccountInfo | 101 | |
| AccountService | GetOptIns | 103 | |
| AccountService | GetRestriction | 104 | |
| AccountService | GetSecurityStatus | 105 | |
| AccountService | GetCAIS | 106 | |
| AccountService | GetParentalControl | 107 | |
| AccountService | GetGameAccountLinks | 108 | |
| AccountService | GetGameAccountInfo | 201 | request `game_account = 1` required |
| AccountService | GetGameAccountRestriction | 203 | request `game_account = 1` required |

The 1.60.1.70245 and 70707 clients also add friends labels (`GetLabels`,
`CreateLabel`, `RenameLabel`, `RemoveLabel`, `OnLabelCreated/Updated/Removed`)
and `AccountService.GetAuthorizedData` (99); build 70009 does not carry
those additions. All examined v2 builds use the same service hashes and the
same `GameUtilities` methods.

### Desktop app (Phoenix)

Authentication: Logon 1, VerifyAuthToken 2, GenerateAuthToken 3;
OnLogonComplete 1, OnLogonQueueUpdate 2, OnLogonQueueEnd 3,
OnExternalChallenge 4.

SessionService: CreateSession 1, RestoreSession 2, DestroySession 3,
GetSignedSessionState 4, GetSessionState 5, MarkSessionAlive 6.

SessionListener: OnSessionCreated 1, OnSessionDestroyed 2,
OnSessionGameTimeWarning 4, OnSessionQueueUpdated 5, OnSessionQueueEnd 6.

## v2 game client messages

This is the v2.client message family, shared with the bna 2.50.6
desktop app (see the Desktop app hash table above). The names
`LogonRequest3`, `LogonResponse3`, and `ResumeRequest` appear in no
examined client and in no bna 2.50.6 routing table; `LogonResponse3`
was removed from `bgs.proto`.

```text
LogonRequest {
  uint32 title_id = 1;              // "WoW" FourCC, not a string
  string platform = 2;
  string locale = 3;
  uint32 application_version = 4;
  LogonOptions logon_options = 10;
}

LogonOptions {
  bytes  auth_token = 1;
  string user_agent = 2;
  string device_id = 3;
  string email = 10;
  string phone_number = 11;
  string auth_platform = 12;
}

VerifyAuthTokenRequest { bytes auth_token = 1; }
GenerateAuthTokenResponse { bytes auth_token = 1; }
GenerateAuthTokenRequest { uint32 title_id = 1; }

LogonCompleteNotification { uint32 error_code = 1; LogonRecord record = 2; }

LogonRecord {
  uint64 account_id = 1;
  repeated account.v2.GameAccountHandle game_account = 2;
  string battle_tag = 3;
  string geoip_country = 4;
  bytes  session_key = 5;
  bool   employee_only_mode = 6;
  string login_ticket = 7;
}

LogonQueueState {
  uint32 position = 1;
  uint64 estimated_queue_exit_time_s = 2;
  uint64 exit_time_deviation_s = 3;
}

LogonQueueUpdateNotification { LogonQueueState state = 1; }

ExternalChallengeNotification {
  string request_token = 1;
  string payload_type = 2;          // "web_auth_url"
  bytes  payload = 3;               // login URL
}

ProcessTaskRequest {
  repeated bgs.protocol.v2.Attribute attribute = 1;
  repeated bgs.protocol.v2.Attribute payload = 2;
}

ProcessTaskResponse { repeated bgs.protocol.v2.Attribute result = 1; }
```

`bgs.protocol.v2.Attribute` is `{string name = 1, Variant value = 2}`.
`bgs.protocol.v2.Variant` uses field numbers 1-6 (`bool`, `int64`,
`double`, `string`, `blob`, `uint64`), unlike v1's 2-10. The v1
`Variant` message cannot be reused for v2.

`bgs.protocol.account.v2.GameAccountHandle` is `{uint64 id = 1,
uint32 title_id = 2, uint32 region = 3}`. Fields 1 and 2 are varints,
unlike v1's fixed32 `id` and fixed32 `program`.

The v2 AccountService request shapes are empty for methods 1, 101, 103-108
and `{game_account = 1}` for 201 and 203. 1.60.1.70245 and 70707 add
`GetAuthorizedData` (99) with `GetAuthorizedDataRequest { repeated string
tag = 1 }` and `GetAuthorizedDataResponse { repeated AuthorizedData data =
1 }`; see `PLAN.md` §A4.

### v2 auth token roles

The desktop/credential-store model separates two tokens:

- `LogonOptions.auth_token` is a cached token from a previous
  `GenerateAuthToken`. A valid token completes logon without a challenge; an
  expired or invalid token triggers `OnExternalChallenge`.
- The `OnExternalChallenge` notification carries `request_token` and the web
  login URL. After the browser login the client presents `auth_token` through
  `VerifyAuthToken` (per the `bgs-dialects.md` sequence); the exact token
  provenance and browser callback are not captured yet. The current Tavern
  implementation conflates the two roles and does not read
  `LogonOptions.auth_token`; see `PLAN.md` §A1.

## Desktop SessionService messages (bna 2.50.6)

The WoW clients do not contain these messages; they are desktop only:

- `CreateSessionRequest` `{1 game_account: account.v2.GameAccountHandle,
  2 options: CreateOptions}` with `CreateOptions {1 mac_address}`.
- `CreateSessionResponse` `{1 session_id: SessionId, 2 variables:
  SessionVariables}`; `SessionVariables` is `{1 creation_timeout_s,
  2 recommended_mark_alive_interval_s, 3 max_mark_alive_interval_s}`.
- `SessionId` `{1 account_id: uint64, 2 game_account:
  account.v2.GameAccountHandle, 3 instance_id: string, 4 region: uint32}`.
- `RestoreSessionRequest` `{1 identity: account.v2.Identity,
  2 session_key: bytes, 3 options: RestoreOptions, 4 state_options:
  StateOptions}` and `RestoreSessionResponse` `{1 session_id, 2 variables}`.
- `SessionListener`: `SessionCreatedNotification {1 status, 2 session_key,
  3 session_id}`, `SessionDestroyedNotification`, `SessionGameTimeWarningNotification`,
  `SessionQueueUpdatedNotification`, `SessionQueueEndNotification`.

The current Tavern protos (`SessionOptions`, keep-alive `SessionVariables`,
`GameAccountHandle` v1, `UpdateSessionRequest`) do not match these; fix per
`PLAN.md` §B.

## Protocol detection

1. `ConnectionService.Connect` is identical in every dialect.
2. The first authentication frame decides:
  - `0x0DECFC01` -> v1 game client
  - `0xC02F8216` -> v2 game client or desktop app
3. For `0xC02F8216`, both dialects use the same authentication message family
   (`LogonRequest` with a varint `title_id`, `LogonCompleteNotification`,
   `LogonRecord`). Differentiators: a `SessionService` frame (`0x7B37D770`) or
   a WebSocket transport marks the desktop app; the account hash
   (`0x62DA0891` desktop, `0x22DC2464` v2 game client) confirms; game
   client v2 uses raw TCP/TLS 1119.
4. `BgsSession.dialect` (`V1Game`, `V2Game`, `V2Desktop`) selects service
   dispatch, listener hashes, and message shapes; it is not derived from a
   version number.

## Implementation status (2026-12-26, updated after §E7)

| Surface | v1 1.13.x | v1 1.14.x-1.15.8 | v2 game client | v2 desktop (bna) |
| --- | --- | --- | --- | --- |
| In-client login (`/client/login/external`) | done, live-verified | done | implemented; browser leg uses the web login flow (PLAN §A2, capture-open) | n/a |
| Web SRP (`/login/...`, `/bnetserver/login/`) | done | done | server route exists; authenticator path carries the token, web SRP/OAuth token binding remains open (PLAN §A2) | n/a |
| BGS logon | done | done (v1) | implemented (`LogonRequestV2`, challenge/cached `auth_token` modal); token format/binding strictness capture-open (PLAN §A1) | n/a |
| Logon completion push | done (`LogonResult`) | done (v1) | implemented (`LogonCompleteNotification`/`LogonRecord`), capture-unverified | n/a |
| External challenge handoff | n/a | n/a | push implemented; exact 1.15.x challenge URL/token callback capture-open (PLAN §A2) | n/a |
| Credential verification | done (`VerifyWebCredentials` 7) | done (7/8; 5 dropped in 1.14.4) | `VerifyAuthToken`/`GenerateAuthToken` + challenge/cached token tables landed; token format/binding capture-open (PLAN §A1) | n/a |
| Account state | complete: 13/15/25/26/30-35/37/44; wrappers match descriptors | complete: 13/25/26/30-37/44/45/46 | complete: 1/99/101/103-108/201/203; `GetSignedAccountState.token` semantics capture-open (PLAN §A4) | v1 AccountService + AccountNotify |
| Realm list ticket / list / join | done (`ProcessClientRequest`) | done (`ProcessClientRequest`) | `ProcessTask` implemented (searches attribute + payload), capture-unverified (PLAN §A5) | n/a |
| GameUtilities extras | n/a | Register/Unregister (11/12) keyed to v1; GetAllValuesForAttribute (10) handled | GetAllValuesForAttribute (2) handled | n/a |
| Queue pushes | done (12/13) | done (12/13) | `LogonQueueUpdateNotification` (2) + NoData end (3) on dialect listener; admission policy capture-open (PLAN §A3) | n/a |
| Desktop session service | n/a | n/a | n/a | complete `SessionService` 1-6; listener pushes 1/2 plus 5/6 for queued desktop restores (REA-verified: the bna session queue rides `SessionListener`, not the logon-queue listener); method 4 never emitted (no game-time source); capture semantics open (PLAN §B) |
| Social / binary-only services | descriptor-backed v1 services + ClubMembership/ClubService/ClubListener (proven bindings); G0 social RPCs are world-connection-only (out of BGS scope) | descriptor-backed v1 services | all v2 game services implemented (friends/presence/whisper/notification/block list/report v3/account/auth) | all 36 bna services registered; channel v2 + club membership + ClubService/ClubListener in-memory backends; 53/56 ClubService proven, 3 unproven bindings ignored |

The work list for all open items is [`PLAN.md`](../PLAN.md). Short version:

- Service coverage is complete: all 50 BGS services (46 descriptor-backed +
  4 binary-only) have handlers or push senders; 53/56 ClubService bindings
  and legacy notification v1 SendNotification/OnNotificationReceived are
  implemented; three ClubService and three legacy v1 bindings remain
  unproven and are ignored with warnings (PLAN §E7).
- Capture-dependent items only: A1 token format/binding strictness, A2
  exact 1.15.x challenge URL/token callback, A3 queue admission, B session
  notification semantics, A4 signed-state token, A5 ProcessTask list choice,
  D2 live captures for 1.15.9/1.60.1/71619/5.5.4/bna 2.50.6.
- C4 WPP/management verification remains open in the WPP fork (non-0x46
  opcode table and `V12_0_0_65390` handler fallback); the 71619 module
  edits remain uncommitted there.
- Nydus/entitlement payload field names stay capture-gated (PLAN §E5).

### Not blocking

- `Command_FetchBleepProxiesRequest_v1` -> `Param_BleepProxyList`
  (`JSONBleepProxyList`) has an empty stub.
- Authenticator verification accepts any non-empty code as a placeholder
  until per-account MFA is wired up.

## Source

- Client descriptors: `management/scripts/extract_bgs_descriptors.py`
- Dialect proof: `management/src/reverse-engineering/wow-classic/
  bgs-dialects.md`
- Per-build protos: `protobuf-decompiler/output/<build>/bgs/low/pb/client/`
  (1.13.2.31650 through 1.15.9.69722, 1.60.1.70009/70170/70245/70707,
  5.5.4.70032)
- Desktop protos: `management/src/reverse-engineering/battle.net/bna/
  2.50.6/16125/proto/bgs/low/pb/client/api/client/v2/`
- v1 realm flow: `management/src/reverse-engineering/wow-classic/
  1.13.2/31650/bgs/realmlist-flow.md`
- v2 live capture procedure: `management/src/reverse-engineering/
  wow-classic/v2-capture-run.md`
- v2 handler shapes: TrinityCore `src/server/bnetserver/Services/`
  and `src/server/proto/Client/api/client/v2/`
- Desktop routing table: `management/src/reverse-engineering/
  battle.net/bna/2.50.6/16125/specification/bgs-service-routing.md`
- Work plan: [`PLAN.md`](../PLAN.md)
