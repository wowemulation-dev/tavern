# BGS Protocol Version Support

> **Status:** the v1 dialect is implemented and verified against a live
> 1.13.2 client. 1.14.x through 1.15.8 and 5.5.3 speak the same dialect
> but are untested end to end. One known divergence: 1.14.4.51829 drops
> `AuthenticationServer` methods 2 through 6, so `GenerateSSOToken` (5) is
> gone for that build and session restore must use the
> Generate/VerifyWebCredentials path (8/7). The v2 **game client** dialect
> (1.15.9, 1.60.1, 5.5.4) is **not** implemented. The v2 **desktop app**
> dialect is partially implemented and is a different protocol.
>
> Protocol facts and proof: `management/src/reverse-engineering/
> wow-classic/bgs-dialects.md`. Everything below is a summary.

## Three dialects, not two

The boundary is not "1.13/1.14 versus 2.x". It is:

| Dialect | Clients | Auth service hash | Transport |
| --- | --- | --- | --- |
| v1 game client | 1.13.0 – 1.15.8, 2.5.3, 3.4.3, 4.4.2, 5.5.3 | `0x0DECFC01` | WoW banner + Aurora frames |
| v2 game client | 1.15.9+, 1.60.1.x, 5.5.4+ | `0xC02F8216` | same framing (unverified) |
| v2 desktop app (Phoenix) | Battle.net Agent/desktop | `0xC02F8216` | WebSocket |

Tavern's existing "v2" code was built from the desktop app's routing
table (`bna 2.50.6`). It therefore has the right auth service hash for
v2 game clients by accident (`0xC02F8216` is shared) but the wrong
messages, wrong account hash, wrong game-utilities hash, and wrong
realm RPC.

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
match no service in the examined clients or the bna 2.50.6 routing
table. They are dead or unverified constants.

## Method IDs

### v1 AuthenticationServer (verified in 1.13.2)

| Function | ID |
| --- | --- |
| Logon | 1 |
| GenerateSSOToken | 5 |
| SelectGameAccount | 6 |
| VerifyWebCredentials | 7 |
| GenerateWebCredentials | 8 |

### v1 AuthenticationClient (verified in 1.13.2)

| Function | ID |
| --- | --- |
| OnLogonComplete | 5 |
| OnLogonUpdate | 10 |
| OnVersionInfoUpdated | 11 |
| OnLogonQueueUpdate | 12 |
| OnLogonQueueEnd | 13 |
| OnGameAccountSelected | 14 |

### v2 game client (verified in 1.60.1)

| Function | ID |
| --- | --- |
| AuthenticationService.Logon | 1 |
| AuthenticationService.VerifyAuthToken | 2 |
| AuthenticationService.GenerateAuthToken | 3 |
| AuthenticationListener.OnLogonComplete | 1 |
| AuthenticationListener.OnLogonQueueUpdate | 2 |
| AuthenticationListener.OnLogonQueueEnd | 3 |
| AuthenticationListener.OnExternalChallenge | 4 |
| GameUtilities.ProcessTask | 1 |
| GameUtilities.GetAllValuesForAttribute | 2 |
| AccountService.GetAccountInfo | 101 |
| AccountService.GetGameAccountInfo | 201 |
| AccountService.GetGameAccountRestriction | 203 |

### Desktop app (Phoenix)

Logon 1, VerifyAuthToken 2, GenerateAuthToken 3; OnLogonComplete 1,
OnLogonQueueUpdate 2, OnLogonQueueEnd 3, OnExternalChallenge 4.

## v2 game client messages

This is the v2.client message family, shared with the bna 2.50.6
desktop app (see the Desktop app hash table above). The names
`LogonRequest3`, `LogonResponse3`, and `ResumeRequest` appear in no
examined client and in no bna 2.50.6 routing table; `LogonResponse3`
in `bgs.proto` is dead.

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

## Protocol detection

1. `ConnectionService.Connect` is identical in every dialect.
2. The first authentication frame decides:
  - `0x0DECFC01` -> v1 game client
  - `0xC02F8216` -> v2 game client or desktop app
3. For `0xC02F8216`, both dialects use the same message family
   (`LogonRequest` with a varint `title_id`, `LogonCompleteNotification`,
   `LogonRecord`). The differentiators are: a `SessionService` frame
   (`0x7B37D770`) -> desktop app; the account hash (`0x62DA0891` ->
   desktop app, `0x22DC2464` -> v2 game client); the transport
   (WebSocket -> desktop app, raw TCP/TLS 1119 with the WoW banner ->
   game client).
4. Set `BgsSession.protocol_version` accordingly, and select the
   service hash table and message types per dialect, not per version
   number.

## Implementation status (2026-11-02)

| Surface | v1 1.13.x | v1 1.14.x | v2 game client |
| --- | --- | --- | --- |
| In-client login (`/client/login/external`) | done | done | unverified (1.60.1 string present, 1.15.9 absent) |
| Web SRP (`/bnetserver/login/srp/`) | done | done | done server-side; wiring unverified |
| BGS logon | done | done (v1) | missing (wrong message) |
| Logon completion push | done | done (v1) | missing (sends `LogonResponse3`) |
| External challenge handoff | n/a | n/a | missing |
| Account state | done | done | missing (hash + methods) |
| Realm list ticket / list / join | done | done | missing (`ProcessTask`) |
| Friends / presence / whisper | logged only | logged only | logged only |

### Gap list for v2 game client support

1. Add the service hashes above (`service_hash.rs`).
2. Add a v2 proto module: `LogonRequest`, `LogonOptions`,
   `VerifyAuthTokenRequest`, `GenerateAuthToken*`, `LogonRecord`,
   `LogonCompleteNotification`, `LogonQueue*`, `ExternalChallenge*`,
   `ProcessTask*`, and `bgs.protocol.v2.Attribute`/`Variant`.
   Do not reuse the v1 `Variant`.
3. Route the existing realm handlers through `ProcessTask`, mapping
   results to `result` instead of `attribute`.
4. Send `OnExternalChallenge` with the web login URL, and accept
   `VerifyAuthToken` as the second step.
5. Push `LogonCompleteNotification` with `LogonRecord`, not
   `LogonResponse3`.
6. Extend `realm_version()` with tuples for the builds actually
   supported: 1.13.2, 1.14.0, 1.15.9, 1.60.1.
7. Rename the realm-address constant: `REALM_ADDRESS` is currently both
   the realm id (`0x01010100`) and the world-host environment variable.

### Not blocking

- `Command_FetchBleepProxiesRequest_v1` -> `Param_BleepProxyList`
  (`JSONBleepProxyList`) is unhandled.
- Authenticator verification is hardcoded to `12345678`.

## Source

- Client descriptors: `management/scripts/extract_bgs_descriptors.py`
- Dialect proof: `management/src/reverse-engineering/wow-classic/
  bgs-dialects.md`
- v1 realm flow: `management/src/reverse-engineering/wow-classic/
  1.13.2/31650/bgs/realmlist-flow.md`
- v2 handler shapes: TrinityCore `src/server/bnetserver/Services/`
  and `src/server/proto/Client/api/client/v2/`
- Desktop routing table: `management/src/reverse-engineering/
  battle.net/bna/2.50.6/16125/specification/bgs-service-routing.md`
