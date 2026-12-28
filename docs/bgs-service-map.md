# BGS Service Map — Game Client Generations and Desktop Tools

**Date:** 2026-12-26. **Source:** `FileDescriptorProto` extractions from every
extracted client (32 game builds), the three desktop bna trees (2.50.6.16125,
2.54.2.18141, `bna-core-framework`), and the live agent (2.42.2.9922).
Descriptors are the ones in `protobuf-decompiler/output/`; rebuild the tables
with `cd load-test && uv run python ../dev/verify_bgs_protos.py --service-map`.

> **Binary-only services (REA, 2026-12-26):** descriptor extraction omits four
> service-only `.proto` declarations whose generated registration code exists
> in clients/tools: `bnet.protocol.club.v1.ClubService` (`0xE273DE0E`, 56
> methods), `ClubListener` (`0x80909D73`, 21),
> `bnet.protocol.notification.NotificationService` (`0x0CBE3C43`, 4), and
> `NotificationListener` (`0xE1CB2EA8`, 1). Actual totals are **50 services**
> (not 46); G6 bna registers **36 services / 251 methods** (not 32 / 169).
> The four hashes and method-id tables are registered in
> `service_hash.rs`/`method_id.rs`. Legacy notification v1
> `SendNotification`/`OnNotificationReceived` and the 53 proven
> ClubService bindings (50 Windows + 3 macOS) plus 19/21 ClubListener
> pushes are implemented (OnUnsubscribe and OnStreamUnreadIndicator are
> defined but never emitted; PLAN §E7); three ClubService bindings
> (AddMember, GetInvitation, SetMessagePinned) and legacy
> Subscribe/Unsubscribe/Publish remain unproven and are ignored with a
> warning (negative REA evidence recorded in PLAN §E7). The tables below
> remain descriptor-derived; see §E7 for verified method ids, generation
> presence, and remaining work.
>
> **G0 world-connection social RPCs (REA, 2026-12-26):** the 1.13.2
> client carries ClubService/ClubListener, notification v1, Friends,
> Presence, UserManager, ClubMembership, Report, and Resources wrappers,
> but computes service hashes from the package-qualified 1.13.2 names
> (`bgs.protocol.*`, e.g. ClubService `0xCBEDD5C7`, ClubListener
> `0x40BE3344`, NotificationService `0x53C8C253`, NotificationListener
> `0xC1490E58`) and sends them over the **world/game connection** as
> opcode `0x36f4` with framing
> `u16 0x36f4, u64 (hash << 32 | method key), u64 0, u32 token,
> u32 payload_size, payload`. They are not sent on the BGS logon
> connection. Tavern stops at the realm-join handoff, so these G0 hashes
> are out of BGS-server scope and are not aliased or dispatched; the
> descriptor_name hashes below remain the only G0 BGS-service hashes
> Tavern handles.

## Generations

Grouped by identical (service -> method) signature. 35 descriptor trees fall
into 7 distinct generations; no two builds in one generation differ in any
BGS service definition or method id.

| Gen | Clients | Dialect | Services | Methods |
| --- | --- | --- | ---: | ---: |
| G0 | 1.13.2.31650, 1.13.2.32600, 1.13.3.33526, 1.13.4.34835, 1.13.5.36325, 1.13.6.37497, 1.13.7.39692 | v1 | 18 | 111 |
| G1 | 1.14.0.40618, 1.14.1.41794, 1.14.1.42032, 1.14.2.42597, 1.14.3.49821, 2.5.3.42328 | v1 | 18 | 108 |
| G2 | 1.14.4.51829, 1.15.0.52186, 1.15.1.53181, 1.15.2.55140, 1.15.3.55515, 3.4.3.53788 | v1 | 18 | 102 |
| G3 | 1.15.8.64272, 4.4.2.60895, 5.5.3.66290 | v1 | 20 | 111 |
| G4 | 1.15.9.69722, 1.15.9.71313, 1.60.1.70009, 1.60.1.70170, 2.5.6.71321, 5.5.4.70032, 5.5.4.71317 | v2 game | 18 | 94 |
| G5 | 1.60.1.70245, 1.60.1.70707, 1.60.1.71619 | v2 game (Forever live) | 18 | 102 |
| G6 | bna 2.50.6.16125, bna 2.54.2.18141, bna-core-framework | v2 desktop | 32 | 169 |

Builds without an extracted descriptor tree (1.13.0/1.13.1, 1.15.4-1.15.7,
2.5.4/2.5.5, 3.4.4/3.4.5, 4.4.0/4.4.1, other 1.60.1 builds) are not assigned
to a generation. 2.5.6.71321 is v2 (G4); 2.5.3.42328 is v1 (G1).

## Full service matrix

Cell = number of rpc methods in that generation (`–` = service absent).
**Tavern** column: `impl` = dispatched handler or server-push sender,
`known` = hash constant + "known, not implemented" log, `none` = no Tavern
constant (falls to the "unknown service" warn).

| Service | Hash | G0 | G1 | G2 | G3 | G4 | G5 | G6 | Tavern |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `channel.v2.membership.ChannelMembershipListener` | `018007BE` | – | – | – | – | – | – | 4 | impl |
| `authentication.AuthenticationServer` | `0DECFC01` | 8 | 8 | 3 | 3 | – | – | – | impl |
| `presence.v2.client.PresenceService` | `138D200C` | – | – | – | – | 4 | 4 | 4 | impl |
| `channel.v2.ChannelListener` | `1AE52686` | – | – | – | – | – | – | 11 | impl |
| `account.v2.client.AccountService` | `22DC2464` | – | – | – | – | 10 | 11 | – | impl |
| `notification.v2.client.NotificationListener` | `2362BECD` | – | – | – | – | – | – | 1 | impl |
| `club.v1.ClubMembershipListener` | `2B34597B` | 8 | 8 | 8 | 8 | 8 | 8 | 8 | impl |
| `report.v2.ReportService` | `3A4218FB` | 1 | 1 | 1 | 1 | – | – | – | impl |
| `user_manager.UserManagerService` | `3E19268A` | 7 | 7 | 7 | – | – | – | – | impl |
| `game_utilities.GameUtilities` | `3FC1274D` | 8 | 8 | 8 | 8 | – | – | – | impl |
| `sns.v2.client.SocialNetworkService` | `4D9BC79B` | – | – | – | – | – | – | 4 | impl |
| `sns.v2.client.SocialNetworkListener` | `4E04F430` | – | – | – | – | – | – | 1 | impl |
| `voice.v3.client.VoiceService` | `4FBC6B97` | – | – | – | – | – | – | 2 | impl |
| `account.AccountNotify` | `54DFDA17` | 4 | 4 | 4 | 4 | – | – | 4 | impl |
| `friends.v2.client.FriendsService` | `5869BE8C` | – | – | – | – | 14 | 18 | 14 | impl |
| `game_utilities.v2.client.GameUtilities` | `5DBB51C2` | – | – | – | – | 2 | 2 | – | impl |
| `whisper.v2.client.WhisperListener` | `62615E21` | – | – | – | 6 | 6 | 6 | 6 | impl |
| `account.AccountService` | `62DA0891` | 12 | 11 | 13 | 13 | – | – | 13 | impl |
| `connection.ConnectionService` | `65446991` | 7 | 7 | 7 | 7 | 7 | 7 | 7 | impl |
| `friends.FriendsNotify` | `6F259A13` | 7 | 7 | 7 | 7 | – | – | – | impl |
| `authentication.AuthenticationClient` | `71240E35` | 10 | 10 | 6 | 6 | – | – | – | impl |
| `channel.v2.ChannelService` | `798D39D1` | – | – | – | – | – | – | 23 | impl |
| `session.v2.client.SessionService` | `7B37D770` | – | – | – | – | – | – | 6 | impl |
| `report.ReportService` | `7CAF61C9` | 2 | 2 | 2 | – | – | – | – | impl |
| `channel.v2.membership.ChannelMembershipService` | `7E525E99` | – | – | – | – | – | – | 3 | impl |
| `presence.v1.PresenceListener` | `890AB85F` | 2 | 2 | 2 | 2 | – | – | – | impl |
| `block_list.v1.client.BlockListService` | `8E8F5FB0` | – | – | – | 6 | 7 | 7 | 6 | impl |
| `club.v1.ClubMembershipService` | `94B94786` | 7 | 7 | 7 | 7 | 7 | 7 | 7 | impl |
| `authentication.v2.client.AuthenticationListener` | `9DA8116B` | – | – | – | – | 4 | 4 | 4 | impl |
| `publication.v2.client.PublicationListener` | `9E8758D9` | – | – | – | – | – | – | 1 | impl |
| `friends.FriendsService` | `A3DDB1BD` | 13 | 13 | 13 | 13 | – | – | – | impl |
| `block_list.v1.client.BlockListListener` | `B5DD8A75` | – | – | – | 2 | 2 | 2 | 2 | impl |
| `diag.DiagService` | `B96F5297` | – | – | – | – | – | – | 3 | impl |
| `challenge.ChallengeNotify` | `BBDA171F` | 2 | 2 | 2 | 2 | – | – | – | impl |
| `user_manager.UserManagerNotify` | `BC872C22` | 4 | 4 | 4 | – | – | – | – | impl |
| `session.v2.client.SessionListener` | `BCA72135` | – | – | – | – | – | – | 5 | impl |
| `authentication.v2.client.AuthenticationService` | `C02F8216` | – | – | – | – | 3 | 3 | 3 | impl |
| `recent_players.v1.client.RecentPlayersListener` | `C20832AF` | – | – | – | – | – | – | 2 | impl |
| `report.v3.client.ReportService` | `C341E463` | – | – | – | – | 1 | 1 | 1 | impl |
| `friends.v2.client.FriendsListener` | `DBC01A89` | – | – | – | – | 7 | 10 | 7 | impl |
| `recent_players.v1.client.RecentPlayersService` | `DD1CE7C2` | – | – | – | – | – | – | 5 | impl |
| `resources.Resources` | `ECBE75BA` | 1 | 1 | 2 | 2 | 2 | 2 | 2 | impl |
| `presence.v2.client.PresenceListener` | `F4729709` | – | – | – | – | 2 | 2 | 2 | impl |
| `notification.v2.client.NotificationService` | `F8E1EB98` | – | – | – | 1 | 1 | 1 | 1 | impl |
| `presence.PresenceService` | `FA0796FF` | 8 | 6 | 6 | 6 | – | – | – | impl |
| `whisper.v2.client.WhisperService` | `FEE1AA14` | – | – | – | 7 | 7 | 7 | 7 | impl |

All service names are `bnet.protocol.<name>`. Hash = FNV-1a 32 of the service
descriptor name.

## Generation deltas

### Service set changes

- G0 -> G1: no service added or removed; method changes only (below).
- G1 -> G2: no service added or removed; method changes only.
- G2 -> G3: +`block_list.v1.client.BlockList{Service,Listener}`,
  +`whisper.v2.client.Whisper{Service,Listener}`,
  +`notification.v2.client.NotificationService`;
  -`report.ReportService` (v1), -`user_manager.UserManager*`.
- G3 -> G4: the v1 social/auth/account set is replaced by the v2 set:
  +`account.v2.client.AccountService`,
  +`authentication.v2.client.Authentication{Service,Listener}`,
  +`game_utilities.v2.client.GameUtilities`,
  +`friends.v2.client.Friends{Service,Listener}`,
  +`presence.v2.client.Presence{Service,Listener}`,
  +`report.v3.client.ReportService`;
  -all v1 auth/account/game_utilities/friends/presence/challenge/report
  services (11 removed).
- G4 -> G5: no service added or removed; method changes only.
- G5 -> G6 (desktop): +16 services — the 14 desktop-only services plus the
  v1 `account.AccountService` and `account.AccountNotify`;
  -`account.v2.client.AccountService`, -`game_utilities.v2.client.GameUtilities`.

### Method-set changes

| Service | Generation(s) | Method ids |
| --- | --- | --- |
| `authentication.AuthenticationServer` | G0, G1 | 1, 2, 3, 4, 5, 6, 7, 8 |
| | G2, G3 | 1, 7, 8 |
| `authentication.AuthenticationClient` | G0, G1 | 1, 2, 4, 5, 6, 10, 11, 12, 13, 14 |
| | G2, G3 | 4, 5, 10, 11, 12, 13 |
| `account.AccountService` | G0 | 13, 15, 25, 26, 30, 31, 32, 33, 34, 35, 37, 44 |
| | G1 | 13, 25, 26, 30, 31, 32, 33, 34, 35, 37, 44 |
| | G2, G3, G6 | 13, 25, 26, 30-37, 44, 45, 46 |
| `game_utilities.GameUtilities` | G0 | 1, 2, 3, 6, 7, 8, 9, 10 |
| | G1, G2, G3 | 1, 2, 6, 7, 8, 10, 11, 12 |
| `presence.PresenceService` | G0 | 1, 2, 3, 4, 5, 7, 8, 9 |
| | G1, G2, G3 | 1, 2, 3, 4, 8, 9 |
| `resources.Resources` | G0, G1 | 1 (GetContentHandle) |
| | G2-G6 | 1 (GetContentHandle), 2 (GetTitleIcons) |
| `account.v2.client.AccountService` | G4 | 1, 101, 103-108, 201, 203 |
| | G5 | 1, 99 (GetAuthorizedData), 101, 103-108, 201, 203 |
| `friends.v2.client.FriendsService` | G4, G6 | 1-14 |
| | G5 | 1-18 (+GetLabels, CreateLabel, RenameLabel, RemoveLabel) |
| `friends.v2.client.FriendsListener` | G4, G6 | 1-7 |
| | G5 | 1-10 (+OnLabelCreated/Updated/Removed) |
| `block_list.v1.client.BlockListService` | G3, G6 | 1-6 |
| | G4, G5 | 1-7 (+PassExternalBlockList) |

All other services have an identical method set in every generation where they
appear (e.g. ConnectionService 1-7 and AccountService v2's shared ids).

## Desktop tooling

### bna (Battle.net desktop app) — G6

32 BGS services, 169 BGS methods. It shares the v2 game-client message family
for auth/social resources and the v1 `account.AccountService` (13 methods,
same set as G2/G3) plus `account.AccountNotify`; it has no v2 AccountService
or GameUtilities. **14 services are desktop-only** (not in any game client):
`channel.v2.ChannelService` (23), `channel.v2.ChannelListener` (11),
`channel.v2.membership.ChannelMembershipService` (3), `...Listener` (4),
`session.v2.client.SessionService` (6), `session.v2.client.SessionListener`
(5), `sns.v2.client.SocialNetworkService` (4), `SocialNetworkListener` (1),
`voice.v3.client.VoiceService` (2),
`recent_players.v1.client.RecentPlayersService` (5), `...Listener` (2),
`diag.DiagService` (3), `publication.v2.client.PublicationListener` (1),
`notification.v2.client.NotificationListener` (1).

The bna binaries also carry the desktop app's own IPC RPC schema,
`bna.rpc.*` (34 service declarations in 18 unique names across the app and
`Battle.net Helper.dll`, e.g. `ApplicationService`, `BrowserService`,
`ChatService`, `RouterService`, `ShopService`, `SocialService`,
`WebFrameService`). That is not BGS; it uses its own `bna.rpc` options
(`service_id`, `method_id` enum values).

### Agent — 2.42.2.9922 (and AgentHelper)

The agent (`ProgramData/Battle.net/Agent/Agent.9922/Agent.exe`, 39 protos;
`AgentHelper.exe`, 5 protos) has **no BGS services** and no `service`
declarations at all: its descriptors are telemetry messages in package
`Blizzard.Telemetry.Distribution.Agent` (26 files) plus `proto_database`.
`ProgramData/Battle.net/bdk` overlay/browser binaries carry no descriptor
table (only code references to `.proto` names).

## Tavern coverage summary

- **Implemented:** 50 services (46 descriptor-backed + 4 binary-only) —
  ConnectionService, v1 AuthenticationServer + AuthenticationClient
  (push), v2 AuthenticationService + AuthenticationListener
  (push), v1/v2 GameUtilities, v1/v2 AccountService, SessionService +
  SessionListener (desktop), PresenceService v2 + PresenceListener v2 (push),
  FriendsService v1 + FriendsNotify v1 (push), FriendsService v2 +
  FriendsListener v2 (push, labels included), WhisperService v2 +
  WhisperListener v2 (push), NotificationService v2 + NotificationListener v2
  (push), BlockListService + BlockListListener (push), ReportService
  v1/v2-legacy/v3, UserManagerService + UserManagerNotify (push),
  PresenceService v1 + PresenceListener v1 (push), DiagService,
  PublicationListener (receive-only, no publication source), VoiceService
  (no voice provider configured), SocialNetworkService + SocialNetworkListener
  (no Facebook integration), RecentPlayersService + RecentPlayersListener,
  ClubMembershipService + ClubMembershipListener (in-memory membership/
  invitation/settings/mention state; seeded server-side), ChannelService/
  ChannelListener + ChannelMembershipService/
  ChannelMembershipListener (in-memory channels, members, messages,
  invitations, roles/suggestions, listener pushes),
  Resources (`GetTitleIcons` empty list and `GetContentHandle` empty
  `ContentHandle`),
  ClubService + ClubListener (binary-only; in-memory club backend, 53/56
  bindings, 19/21 pushes),
  legacy notification NotificationService + NotificationListener
  (binary-only; SendNotification relay + OnNotificationReceived push),
  ChallengeNotify/AccountNotify (logged/ignored).
- **Known, not implemented:** no service-level stubs remain; method-level
  unproven bindings stay open and are ignored with a warning — three
  ClubService methods (AddMember, GetInvitation, SetMessagePinned) and
  legacy notification v1 Subscribe/Unsubscribe/Publish. Negative REA
  evidence for all six bindings is recorded in PLAN §E7; server tests
  assert they produce no fabricated replies. Two ClubListener pushes
  (OnUnsubscribe, OnStreamUnreadIndicator) are defined but never emitted.
  Descriptor-backed 46 services and all four binary-only services have
  handlers or push senders (empty-state/no-backend services noted above).
  G0 social RPCs are world-connection-only and not part of Tavern's BGS
  server.
- **No constant:** none — 50 BGS service hashes have constants (46
  descriptor-backed + 4 binary-only from REA); `report.v2.ReportService`
  `0x3A4218FB` and the 12 desktop-only ones were added in PLAN §E1. Gap
  detail in [branch-verification.md](branch-verification.md) §6.
- **Message coverage:** all 650 distinct client BGS message simple names
  are covered by `crates/tavern-bgs/proto/bgs.proto` (779 messages
  including collision aliases); `dev/verify_bgs_protos.py` reports
  650/650 covered, 0 missing, 779 tavern messages (779 exact, 0
  non-exact), 50/50 services dispatched.
