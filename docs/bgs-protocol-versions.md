# BGS Protocol Version Support

> **Status:** Research. v1 (1.13.2) is implemented. v2 (1.14.0 / 2.5.1) is
> planned. The dispatch mechanism is the same; only hash values and some
> message fields differ.

Both protocol versions use protobuf framing with a `Header` containing
`service_hash` + `method_id`. The differences are:

## Service Hashes

| Service | v1 (1.13.2) | v2 (1.14.0 / 2.5.1) |
|---|---|---|
| ConnectionService | `0x65446991` | `0x65446991` (same) |
| AuthenticationService | `0x0DECFC01` | `0xc02f8216` |
| AuthenticationListener | `0x71240E35` | `0x9da8116b` |
| SessionService | `0x7E9859A3` | `0x7b37d770` |
| SessionListener | — | `0xbca72135` |
| GameUtilitiesService | `0x3FC1274D` | TBD |

## Auth Command IDs

Source: RE routing table from `bna/2.50.6/16125/bgs-service-routing.md`.

### AuthenticationService (client → server)

| Function | v1 ID | v2 ID | v2 Routing Key |
|---|---|---|---|
| Logon | 1 | 1 | `0xC02F8216C0000001` |
| VerifyWebCredentials / VerifyAuthToken | 7 | 2 | `0xC02F8216C0000002` |
| GenerateSSOToken / GenerateAuthToken | 5 | 3 | `0xC02F8216C0000003` |

### AuthenticationListener (server → client)

| Function | v1 ID | v2 ID | v2 Routing Key |
|---|---|---|---|
| OnLogonComplete | 5 | 1 | `0x9DA8116BC0000001` |
| OnLogonQueueUpdate | 12 | 2 | `0x9DA8116BC0000002` |
| OnLogonQueueEnd | 13 | 3 | `0x9DA8116BC0000003` |
| OnExternalChallenge | — | 4 | `0x9DA8116BC0000004` |

### SessionService (client → server)

| Function | v1 ID | v2 ID | v2 Routing Key |
|---|---|---|---|
| CreateSession | 1 | 1 | `0x7B37D77040000001` |
| RestoreSession | 2 | 2 | `0x7B37D77040000002` |
| DestroySession | 3 | 3 | `0x7B37D77040000003` |
## New in v2

- **`LogonRequest3`** adds `Compatibility` (u64) field.
- **`LogonResponse3`** replaces `OnLogonComplete`. Adds module data, ping
  timeout, regulator rules, account/game account metadata, logon failure
  count, and RAF data.
- **`SingleSignOnRequest3`** takes raw `SsoId` bytes and `Compatibility`,
  replacing `SessionId.instance_id` hex string.
- **`ResumeRequest`** (method 1) and **`ResumeResponse`** (method 1) for
  session resume with account name + game account region.

## Protocol Detection

The first frame (`ConnectRequest`) has the same `service_hash` in both
versions. Detection happens on the second frame (`LogonRequest` or equivalent):

- If `service_hash == 0x0DECFC01` → v1
- If `service_hash == 0xc02f8216` → v2

Set `BgsSession.protocol_version` from that point. All subsequent dispatch
and response messages use version-specific method IDs and message types.

## Implementation Plan

1. Add v2 hash constants to `service_hash.rs`.
2. Add `protocol_version: Option<u8>` to `BgsSession`.
3. Add v2 method ID constants.
4. In `dispatch_frame`, detect version on first auth frame.
5. Add v2 handler branches that call version-specific functions.
6. Add v2 proto messages (`LogonRequest3`, `LogonResponse3`, `ResumeRequest`,
   `ResumeResponse`).
7. Wire v2 response building (regulator rules, account metadata, etc.).
8. Update `handle_restore_session` to accept both v1 (instance_id hex) and
   v2 (raw SsoId bytes) formats.

## Source

- WowPacketParser `BattleNet.V37165/Parsers/Authentication.cs`
- WowPacketParser `Enums/Battlenet/Command.cs`
- Tavern RE docs `tavern-interop-analysis.md`
- Tavern `service_hash.rs` (v1 hashes)

## Channel Detection

WowPacketParser uses a `BattlenetChannel` enum (byte) mapped from
`service_hash`. Both v1 and v2 embed the channel in the same Header
proto field. Detection works by reading `service_hash` on the first
non-ConnectionService frame and matching against known v1/v2 hashes.
