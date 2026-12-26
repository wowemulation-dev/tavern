# Protocol Overview

Tavern reimplements the Battle.net account and authentication surfaces retired
or preserved WoW Classic clients need to log in. This page is the high-level
map; details live in the linked documents.

## Three BGS dialects

The BGS dialect boundary is not "1.13/1.14 versus 2.x":

| Dialect | Clients | Auth hash | Transport |
| --- | --- | --- | --- |
| v1 game client | 1.13.0-1.15.8, 2.5.3, 3.4.3, 4.4.2, 5.5.3 | `0x0DECFC01` | raw TCP/TLS 1119, WoW banner, Aurora frames |
| v2 game client | 1.15.9+, 1.60.1.x (Forever), 2.5.6+, 5.5.4+ | `0xC02F8216` | raw TCP/TLS 1119, same banner (post-TLS framing unverified) |
| v2 desktop app | bna 2.50.6 (Phoenix) | `0xC02F8216` | WebSocket `v1.rpc.battle.net` |

See [`docs/bgs-protocol-versions.md`](bgs-protocol-versions.md) for service
hashes, method IDs, message shapes, and implementation status. Dialect work
and open gaps are tracked in [`PLAN.md`](../PLAN.md).

## Authentication paths

Every client converges on the same shared account/ticket backend, but reaches
it over a different transport and login flow:

| Consumer | Transport | Credential proof |
| --- | --- | --- |
| Game client 1.13.x | BGS v1 raw TCP (port 1119) + `/client/login/external`, then BGS RPC `Logon` → `VerifyWebCredentials` | plaintext |
| Game client 1.14.x-1.15.8 | BGS v1 raw TCP (port 1119) + `/client/login/external` or web SRP (`/login/...`, `/bnetserver/login/`) | plaintext (web SRPv2 on some paths) |
| Game client 2.5.3, 3.4.3, 4.4.2, 5.5.3 | BGS v1 raw TCP (port 1119) + `/bnetserver/login/` with `LoginForm` | BnetSRP6v2 |
| Game client 1.15.9+, 1.60.1.x, 2.5.6+, 5.5.4+ | BGS v2 raw TCP/TLS (port 1119), `Logon` → `OnExternalChallenge` → web login → `VerifyAuthToken` | browser web login plus v2 auth token |
| Human in a browser | `/login/{locale}/` web flow | BnetSRP6v2 (proof computed client-side) |
| Battle.net desktop app (Phoenix) | BGS v2 WebSocket + SessionService, then `POST /token` RFC 8693 token-exchange | v2 auth token plus OAuth token exchange |

The v2 game-client flow is implemented from client descriptors but is not
live-verified; the browser leg and token binding are open in `PLAN.md` §A.
The desktop app uses the shared v2 auth message family and the v1 account
hash (`0x62DA0891`); its SessionService is tracked in `PLAN.md` §B.

The in-game and browser paths end in an opaque **service ticket**
(`ST=<region>-<hex>-<accountId>`) that the OAuth `/authorize` endpoint consumes
to mint an authorization code. The v2 game client returns a BGS `auth_token`
to `VerifyAuthToken`; the desktop app exchanges its BGS JWT for a DPLT
platform token.

## Where the details live

- [`docs/bgs-protocol-versions.md`](bgs-protocol-versions.md) — BGS dialect
  service hashes, method IDs, message shapes, and implementation status.
- [`docs/srp.md`](srp.md) — the BnetSRP6v2 parameters and byte-order
  conventions (2048-bit modulus, generator 2, PBKDF2-HMAC-SHA-512 KDF,
  SHA-256 session hashes).
- [`docs/oauth-oidc-implementation.md`](oauth-oidc-implementation.md) — the
  OAuth/OIDC endpoints, grant types, token formats, and JWT claims.
- [`docs/architecture.md`](architecture.md) — service topology, data model,
  request flow, and the game-client authentication boundary.
- [`PLAN.md`](../PLAN.md) — active dialect work list and verification steps.

## Out of scope

- The legacy 256-bit realm SRP6 (retail 2.4.3/3.3.5a) — Tavern uses the
  modern 2048-bit BnetSRP6v2, not the legacy variant.
- The world/gameplay server — tavern completes the pre-realm-join handoff
  (`Command_RealmJoinRequest_v1` via v1 `ProcessClientRequest` or v2
  `ProcessTask` → `Param_ServerAddresses` + `Param_JoinSecret` +
  `Param_RealmJoinTicket` + `Param_BnetSessionKey`, world address from
  `REALM_ADDRESS`/`REALM_PORT`) and stops there; the world server is an
  external integration.
- Store, payments, wallet, and social surfaces — stubbed or omitted. See the
  Commerce surface section of [`docs/architecture.md`](architecture.md).
