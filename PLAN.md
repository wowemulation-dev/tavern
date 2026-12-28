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
| v2 game client | 1.15.9+, 1.60.1.x (Forever), 2.5.6+, 5.5.4+ | `0xC02F8216` | raw TCP/TLS 1119, same banner (post-TLS mux unverified) |
| v2 desktop app | bna 2.50.6 (Phoenix) | `0xC02F8216` | WebSocket |

The v2 game client and the desktop app share the `v2.client` authentication
message family (verified in the bna 2.50.6 routing table). They differ in
the session services, the account hash, the transport, and the Phoenix
app-level RPCs. One v2 proto module serves both.

Descriptor-level facts are verified for 1.15.9.69722, 1.60.1.70009/70245/70707,
5.5.4.70032, and the pinned Forever target 1.60.1.71619 (extracted
2026-12-26, byte-identical to 70245 for every service tavern implements).
1.60.1.70245 and 70707 add `AccountService.
GetAuthorizedData` (99) and friends labels compared with 1.15.9; build
70009 does not carry those additions.

## Landed (November 2026)

| Commit | Change |
| --- | --- |
| `b64011f` | v2 game-client BGS dialect: hashes, method IDs, proto messages, dialect dispatch, LogonRequestV2, OnExternalChallenge, VerifyAuthToken, GenerateAuthToken, LogonCompleteNotification/LogonRecord, ProcessTask, AccountService 1/101/201/203, v2_auth_tokens, realm_version tuples for 40618/69722/70245 |
| `53b38ef` | v2 AccountService response shapes for 1/101/201/203 |
| `01d6af9` | GameUtilities dispatch keyed on `(service_hash, method_id)` |
| `e2379bb` | v2 auth token read from `authToken` query param and bound at web login (direct `/client/login/external` path only) |

The v2 implementation is **not live-verified** against a real client, but
the synthetic load-test client now covers the v2 paths end to end (112
Rust unit tests plus the `v2logon`/`v2full`/`desktop`/`desktoprestore`
flows, live-verified against the local stack 2026-12-26). The structural
gaps found in the 2026-12-26 review (§A-§C) have landed; what remains is
capture-dependent detail (§A1 token format, §A2 challenge URL, §A3 queue
admission, §D live captures — postponed) and the §C4 leftover (WPP
71619 opcode naming is blocked without a 70245/12.1.7 reference image or
a client-side name source; the binary has only numeric dispatch and its
channel/slot order differs from both `V1_60_1_70245` and `V12_1_7` —
see C4; the rest of §C4 landed 2026-12-26 — WPP decoder `97d4288bc`,
doc split `3b8f5d77`).

## Landed (December 2026, second pass)

| Commit | Change |
| --- | --- |
| `315a34c` | A3/A4 (partial)/A5/A6: dialect-aware queue frames (`LogonQueueUpdateNotification`/`LogonQueueState`, NoData end frame, dialect listener hash in `dequeue_next`, queue match by session id), v1/v2 GameUtilities dispatch fixes (Register/UnregisterUtilities moved to the v1 hash with 1.14.0 shapes, `GetAllValuesForAttribute` 10/2 handled, `ProcessTaskRequest.payload` searched), dead v2 constants removed, v2 social hashes added with FNV tests, `LogonRequest` field 18 removed, verified realm tuple table for 28 builds with warn-and-derive fallback (v2 never gets the 1.13.2 tuple), AccountService dispatch keyed on service hash, `GetGameAccountInfoRequest` decoded |
| `cee2d83` | Dependency updates clearing the `cargo deny` pre-push gate (rustls 0.23.49, serde_json 1.0.157, tokio 1.54.2, rustls-webpki 0.103.17, webpki-roots 1.0.12, pin-project-lite 0.2.19), bgs-server/account-server TLS migrated off the deprecated rustls 0.23.49 builder APIs, `deny.toml` ignore list pruned (8 fixed/stale entries removed) and the five lettre 0.11.x advisories ignored with per-advisory justification (SMTP transport only; fixes land only in 0.12), `deny.toml` now tracked |
| `e7dca46` | Forever pin reconciled: live `_forever_` install confirmed as 1.60.1.71619 (Wow.exe version string, 2026-12-23); realm tuple added (29 builds); `wow-patcher`'s 71427 record flagged stale (separate repo) |
| `a75e6d1` | Realm tuples for the three remaining live installs (1.15.9.71313, 2.5.6.71321, 5.5.4.71317 — version strings read 2026-12-26); all four wine-prefix installs hit exact tuples (32 builds). `wow-patcher` refreshed in its own repo (`24d3039`) |
| `66d8fdc` | A1 structural + A2 authenticator carry: migration 0027 splits `v2_auth_tokens` into challenge (session-bound, single-use, 5-min) and cached (30-day, revocable, multi-use) kinds; `handle_logon` reads `logon_options.auth_token` and completes logon from a valid cached token; `GenerateAuthToken` persists a 32-byte cached token for authenticated accounts only; `VerifyAuthToken` consumes with a session check; `pending_authenticators` carries and binds the token at DONE. Capture-dependent details (token format, binding strictness, revoke triggers) remain open |
| `31209f3` | A4 complete: v2 AccountService handlers 99/103-108 (descriptor-verified shapes against 1.15.9.69722 and 1.60.1.70245; `GetAuthorizedData` is 1.60.1.70245+ only), `AccountInfo` populated from the account row, `GetSignedAccountStateResponse.token` left unset (no proven signed-state source), `VariantV2` converted to a real `oneof` with a wire test pinning field numbers 1-6, `SecurityStatusV2` named to avoid the v1 collision |
| `26d80a5` | B1/B2: desktop SessionService rebuilt on the bna 2.50.6 schemas (tavern-invented messages deleted), restore by session key (new `bgs_sessions::find_valid_by_session_key` + `.sqlx` cache), `OnSessionCreated`/`OnSessionDestroyed` pushes on `0xBCA72135`, `DestroySession` returns NoData, methods 4/5/6 added, listener hash out of the "v1 not implemented" arm. Migration 0027 verified against a live Postgres 16; 108 tests |
| `999accb` | C1/C2/C3: v1 AccountService 45/46 (1.14.4+, `AccountInfo` populated from the account row), `GetGameTimeRemainingInfoResponse`/`GetGameSessionInfoResponse` wrapper fixes (pre-C1 shapes matched no descriptor), methods 15/35/37/44 explicit, v1/v2 name collisions resolved by convention (`AccountInfoV2`/`CAISV2` for v2, plain names for v1), Resources `GetTitleIcons` empty response, auth-removal benign note in `bgs-protocol-versions.md`; 112 tests |
| — | 71619 descriptor extraction (no code change): `protobuf_decompiler` ran against the live Forever binary — 137 protos, every v2 file tavern implements byte-identical to 70245 modulo header, all eleven service hashes recompute from the embedded descriptor names, no session service and no v1 account/auth surface. Closes the last §A item |
| `dbb07de` | D1 server fixes surfaced by the synthetic client: `complete_authentication` loads the account battle tag (LogonRecord/AccountInfo/bgs_sessions row all read `session.battle_tag`, and only the restore path set it) and persists the v2 restorable session row — the `bgs_sessions` insert previously lived only in the v1 GenerateSSOToken path, so `find_valid_by_session_key` had nothing to find and desktop restore always failed |
| `291290c` | D1 load-test client: `bgs_pb2.py` regenerated (protobuf runtime 7.37.1), new flows `v2logon`/`v2full`/`desktop`/`desktoprestore` (challenge logon with the mirrored web-login leg, cached re-logon, SessionService + listener pushes, restore by issued key); broken v1 `restore` flow dropped — no v1 client has a session service |
| `97d4288bc` (WPP fork) | C4: protobuf BGS frame decoder in WPP — `BgsFrameHandler` + descriptor-verified proto copy in `WowPacketParser.Proto`, `(service hash, method id)` map over the v1/v2/desktop services, `Header.is_response` request/response selection, hex fallback; `BattlenetHandler` routes Classic/MoP-Classic/Forever builds to it; 12 round-trip tests (suite 9478). Related: 71619 WPP registration pending in the RE-pass working tree; management 1.14.4/51829 doc split (`3b8f5d77`, local-only) |
| `8380f1b6f` (WPP fork) | C4: 69876 table binary-verified for its 0x46 SMSG space — 721/721 `(name, value)` pairs match the decoded-70245 dispatch extraction exactly (value-based naming = independent cross-check); verification status and the unverified non-0x46/handler boundaries recorded in the module header comment |
| `3ab6e60` | E1 (new PLAN §E): all 46 BGS service hashes registered — 13 added (`report.v2.ReportService` via `REPORT_SERVICE_V2_LEGACY`, 12 desktop-only bna services) with FNV tests and dispatch arms; `docs/bgs-service-map.md` added (7 generations, 46 services, 992 messages); branch RE verification (`dc1ed02`) and live bna/agent extraction (`157321d`); 114 tests |
| `7c1e4a0` | E3.1: Presence v2 — 20 presence.v2 messages + 2 enums; PresenceService dispatch (BatchSubscribe 3, BatchUnsubscribe 4, Query 5, Update 6) with per-account in-memory field store and per-session subscriptions; OnPresenceStateUpdated pushes on `0xF4729709`; tests; 116 tests; 183 tavern messages (478 client names remaining) |
| `eba0cc1` | E3.2 (v2 half): Friends v2 — 51 friends.v2 messages + FriendLevel enum; FriendsService handlers 1-18 (invitations, friends, state, labels) with in-memory per-account state; FriendsListener pushes 1-10 on `0xDBC01A89`; tests; 118 tests; 234 tavern messages (450 names remaining) |
| `23015d8` | E3.2 (v1 half): Friends v1 — 30 friends.v1 messages incl. InvitationParams/Role; entity `Identity` restored (desktop account.v2 identity now `IdentityV2`); FriendsService handlers 1-14 + FriendsNotify pushes 1-7 on `0x6F259A13` with in-memory v1 state; tests; 120 tests; 265 tavern messages (451 client simple names remaining) |
| `52f6a7f` | E3 item 3 (whisper half): Whisper v2 — 25 messages incl. shared MessageId/ExternalMessageId/Event/Embed types and 6 enums; WhisperService handlers 1-7 + WhisperListener pushes 1-6 on `0x62615E21` with in-memory history and view markers; tests; 121 tests; 290 tavern messages (427 client simple names remaining) |
| `725b97e` | E3 item 3 (notification half): Notification v2 — 5 messages; NotificationService SendNotification builds the Notification from session identity and pushes to the target session on `0x2362BECD` (no subscribe RPC on the listener); bna 2.50.6 deprecated Filter.deprecated_handle omitted; tests; 122 tests; 295 tavern messages (422 client simple names remaining) |
| `922f36a` | E3 item 3 (block_list half): BlockList v1 — 13 messages (SubscribeResponseV3); BlockListService handlers 1-7 with persistent and session-scoped blocks, BlockListListener pushes 1-2 on `0xB5DD8A75`, disconnect cleanup extended; verifier trailing V-number suffix handling; tests; 123 tests; 308 tavern messages (410 client simple names remaining) |
| `a896fa1` | E3 item 3 (report): ReportService v1/v2-legacy/v3 — 20 messages; handlers decode each generation's request shape, log the payload, reply NoData; v3 enums omitted (realized_enum uint32 fields, value-name collision); tests; 124 tests; 328 tavern messages (395 client simple names remaining) |
| `068835c` | E3 item 3 (user_manager): UserManager v1 — 13 messages (V2/V3/V4 collision suffixes); UserManagerService handlers 1/10/11/20/21/40/51 with in-memory recent/blocked lists and session blocks; UserManagerNotify pushes 1/2/11/12 on `0xBC872C22`; disconnect cleanup extended; tests; 125 tests; 341 tavern messages (390 client simple names remaining) |
| `c0fa874` | E3 item 4 (presence v1): Presence v1 — 19 messages, OperationType enum; PresenceService handlers 1/2/3/4/5/7/8/9 with in-memory per-entity fields and per-session subscriptions; PresenceListener pushes 1/2 on `0x890AB85F`; disconnect cleanup extended; tests; 126 tests; 360 tavern messages (378 client simple names remaining) |
| `769d644` | E3 item 4 (desktop half 1): DiagService, PublicationListener, VoiceService — 17 messages + 3 voice enums; diag variables/query, voice empty acknowledgements (no provider), publication inbound ignored; tests; 127 tests; 377 tavern messages (365 client simple names remaining) |
| `178ed08` | E3 item 4 (desktop half 2): SocialNetwork v2 + RecentPlayers v1 — 23 messages + FacebookProfilePictureType enum; Facebook acknowledgements (no integration), per-account recent players with program-filtered clear and listener pushes 1/2 on `0xC20832AF`; disconnect cleanup extended; tests; 128 tests; 400 tavern messages (350 client simple names remaining) |
| `43b0d66` | E3 item 4 (club_membership): ClubMembership v1 — 40-message closure + 4 club enums; ClubMembershipService handlers 1-7 with empty state/no club backend; ClubMembershipListener inbound ignored; known-v1 arm removed; tests; 129 tests; 440 tavern messages (315 client simple names remaining) |
| `74cd9bc` | E3 item 4 (channel v2): ChannelService/Listener + ChannelMembershipService/Listener — 73 new messages (82-message closure) + RoleState/ChannelRemovedReason/PrivacyLevelV2 enums; empty channel/membership responses, listener inbound ignored, known-desktop arm removed; all 46 BGS services implemented; tests; 130 tests; 513 tavern messages (260 client simple names remaining) |
| `f02144e` | E3 item 5: method-level gaps closed — ConnectionService Bind (2)/Encrypt (6) responses, Resources GetContentHandle (1) with ContentHandleRequest + empty ContentHandle, explicit v1 AccountService Subscribe/Unsubscribe NoData arms; tests; 131 tests; 515 tavern messages (258 client simple names remaining) |
| `339bf55` | E5: Nydus web API paths, BGS key-fingerprint bundle, telemetry `/data`+`/collect`, entitlement `GetOwnedLicenseIds` (Bearer JWT, scope, account_licenses), GeoIP headers, CN-host routing, CN OAuth issuer discovery test; endpoint tests; 137 tests |
| `31352a8` | E2 + E6: final 225 client BGS messages + 13 enums imported (650/650 BGS simple names covered; 740 tavern messages, 728 exact, 12 known pre-existing non-exact); verifier message-coverage and service-dispatch gates (46/46 implemented, 0 failures); PLAN/docs updated |
| `76f4d81` | A1 remaining: password change calls `v2_auth_tokens::revoke_account` (cached v2 tokens invalidated; integration test mint→change→revoked); stale listener/service_hash comments and PLAN current-state matrix rows refreshed |
| `788eddb` | E4 behavioral depth: in-memory Channel v2 backend — channels/members/messages/invitations/roles/suggestions, ChannelListener + ChannelMembershipListener pushes, membership state, disconnect cleanup; full channel flow test; 137 tests |
| `c0ff573` | E4 behavioral depth: in-memory ClubMembership backend — seeded clubs/members/invitations, shared settings, mention view/history, filter/order/limit, RemoveStreamMentions/AdvanceViewTime pushes, ClubMembershipListener on `0x2B34597B`, disconnect cleanup; membership flow test; 137 tests |
| `d64de67` | E7 binary-only service registry: four REA-verified service hashes + FNV tests, method-id modules (ClubService 56, ClubListener 21, legacy NotificationService 4, legacy NotificationListener 1), known-not-implemented dispatch arms; verifier manual binary-only-service/method table (50 services: 46 implemented, 4 known-not-implemented, 0 failures); 139 tests |
| `c6dfdf8` | E7 legacy notification v1 + binding audit: exact `NotificationV1`/`TargetV1` collision shapes (Subscription.target fixed to TargetV1), legacy SendNotification relay + OnNotificationReceived push on `0xE1CB2EA8`/`0x80000001`; unproven Subscribe/Unsubscribe/Publish omitted; ClubService 50/56 + ClubListener 21/21 bindings recorded; 140 tests; 742 messages (730 exact), 50 services (48 implemented, 2 known-not-implemented), verifier 0 failures |
| `8092282` | E7 ClubService/ClubListener: 37 club.v1.client collision aliases from 1.60.1.71619 descriptors + 4 nested type-reference corrections; 50 proven ClubService methods with in-memory clubs/streams/messages/members/roles/states/invitations/suggestions/tickets/bans/settings and 19/21 ClubListener pushes (OnUnsubscribe and OnStreamUnreadIndicator defined but never emitted); six unproven bindings remain logged no-ops; disconnect cleanup; flow test; 141 tests; 779 messages (767 exact), 50/50 services dispatched, verifier 0 failures |
| `1ae03a5` | E7 macOS-bna ClubService getters: REA evidence (battle.net-core SHA-256 `66efaa15…`, file-string offsets) proved GetMember/GetSuggestion/GetStream request/response bindings; implemented the three handlers and extended the flow test; remaining unproven bindings are AddMember, GetInvitation, SetMessagePinned; 141 tests; verifier unchanged 50/50 services, 0 failures |
| `c15b108` | E7 per-generation shape audit: resolved all 12 known message-shape deltas (ObjectAddress/ErrorInfo, LogonOptions/LogonQueueUpdateRequest, PrivacyInfo/AccountState/response tags, GameTimeRemainingInfo/GameSessionInfo/IgrId, G5 AccountLevelInfo) and added IdentityVerificationStatus/GameInfoPrivacy enums; verifier now 779/779 exact (0 non-exact), 50/50 services; G0 REA import blocker recorded (2700 s timeout/OOM); 141 tests |
| `a371e65` | E7 negative-binding and G0 closure: bounded 1.13.2 disassembly proved G0 social wrappers hash package-qualified `bgs.protocol.*` names (ClubService `0xCBEDD5C7`, ClubListener `0x40BE3344`, NotificationService `0x53C8C253`, NotificationListener `0xC1490E58`, plus Friends/Presence/UserManager/ClubMembership/Report/Resources) and send them over the world/game connection opcode `0x36f4`, not the BGS logon connection; no G0 aliases added (out of scope), G0 hashes pinned in `service_hash.rs`; negative REA evidence recorded for AddMember/GetInvitation/SetMessagePinned and legacy v1 Subscribe/Unsubscribe/Publish; tests assert all six unproven bindings return no fabricated replies; 142 tests; verifier 50/50 services, 779/779 exact, 0 failures |
| `1b302e5` | D3/F7 docs refresh: `docs/bgs-protocol-versions.md` implementation status updated after §E7 (all 50 services + binary-only bindings, capture-gated items, WPP leftover); branch-verification F7 marked fixed |
| `3ca0b35` | C4 71619 opcode audit: decoded 71619 binary verified high-range SMSG dispatch base `0x470000`, range `0x38E` (911 slots), table `0x14067a92c`, case 1 `SMSG_AUTH_RESPONSE` builder matching V12 handler shape; extracted 25 SMSG switches/1675 slots; confirmed current 71619 -> `V1_60_1_70245` mapping (0x46xxxx) matches zero slots; builder index probes show 71619 order differs from both 70245 and V12_1_7 (`SMSG_SPELL_VISUAL_LOAD_SCREEN` 0x70, `SMSG_RAID_DIFFICULTY_SET` 0x259); recorded naming blocker (no opcode-name strings; WPP active handlers cover only 417/1407 server names, 217/721 in 0x46) and remaining 71619 table reconstruction, non-0x46 entries, and V12 handler fallback as open; WPP working tree untouched/uncommitted |
| `f96fd52` | E3 shared friends v1/v2 graph: friendship adds/removes mirror across both per-dialect views, attribute updates convert between v1 `Variant` and v2 `VariantV2`, per-dialect-only fields stay in their view; cross-version create/update/remove test; 143 tests; full gates + verifier 0 failures |
| `20c4c85` | E3/E4 presence initial state on batch subscribe: v2 BatchSubscribe returns stored `PresenceFieldState` entries via one `OnPresenceStateUpdated` frame (empty accounts omitted); v1 BatchSubscribe returns one `OnSubscribe` snapshot for every requested entity; tests; 144 tests; full gates + verifier 0 failures |
| `2e115ef` | B session-queue fix: queued desktop `RestoreSession` now completes — REA (bna 2.50.6 Windows) proved the session queue rides `SessionListener` 5/6 (`BattleNetSessions::RegisterServices`), not the `AuthenticationListener` logon queue; restores validate the key first, pre-compute `RestoreSessionResponse` + `OnSessionCreated`, and dequeue delivers `OnSessionQueueEnd` + completion; dead `QueueEntry.sso_id` removed (sso_id/sso_secret are v1 `LogonResult` realm-join credentials); queue ticker kind-aware; 147 tests; full gates + verifier 0 failures |

The December fixes are descriptor-verified and unit-tested, not
capture-verified; the v2 paths remain unverified against a real client.

`docs/bgs-protocol-versions.md` and the other Tavern documents were aligned
with this plan on 2026-12-26. Keep their status tables and gap lists refreshed
as the items below land.

## Current state matrix

| Surface | v1 game client | v2 game client | v2 desktop app |
| --- | --- | --- | --- |
| In-client login (`/client/login/external`) | done, live-verified (1.13.2) | not verified; v2 browser leg uses the web flow (see A2) | n/a (web only) |
| Web SRP / browser login | done for 1.13/1.14 routes | server route exists; authenticator path binds the token (`66d8fdc`); web SRP + OAuth binding pending the captured URL format | done |
| BGS logon (`Logon` method 1) | done | implemented (`LogonRequestV2`); cached-token logon reads `LogonOptions.auth_token` (`66d8fdc`), capture-unverified | same shared path |
| Logon completion push | done (`LogonResult`) | implemented (`LogonCompleteNotification`/`LogonRecord`), capture-unverified | same shared path |
| External challenge handoff | n/a | implemented push, **URL points at POST-only `/client/login/external`** | shared |
| Credential verification | done (`VerifyWebCredentials` 7) | token model landed (`66d8fdc`: challenge/cached kinds, session-bound consume, persisted cached tokens; password change revokes cached tokens); token format pending capture | shared |
| Account state | 13/30-34 implemented, 33/34 wrappers fixed, 15/25/26/35/37/44 explicit NoData/empty responses, 45/46 implemented (1.14.4+), 99/101/103-108/201/203 not in v1 | 1/99/101/103-108/201/203 implemented, dispatch keyed on service hash, `GetSignedAccountStateResponse.token` unset (unproven; see A1/A4) | v1 hash `0x62DA0891` handled by v1 path |
| Realm list / join | done (`ProcessClientRequest`); verified realm tuple table for 32 builds (all four live installs exact), warn-and-derive fallback | `ProcessTask` implemented (reads `attribute` and `payload`), shared command logic, capture-unverified | n/a |
| GameUtilities other methods | 1.14+: Register/UnregisterUtilities keyed to v1 hash with 1.14.0 shapes (`UnregisterUtilities` is NO_RESPONSE); `GetAllValuesForAttribute` (10) handled, empty list | `GetAllValuesForAttribute` (2) handled, empty list | same |
| Session service | n/a | n/a | create/restore/destroy + methods 4-6 implemented on bna 2.50.6 schemas; `OnSessionCreated`/`OnSessionDestroyed` pushes on `0xBCA72135`; queued restores notified via `OnSessionQueueUpdated`/`OnSessionQueueEnd` (5/6) and complete on dequeue (REA-verified session queue); clean destroy (D2 step 5) capture-pending |
| Queue pushes | done (methods 12/13) | v2 shapes implemented (`LogonQueueUpdateNotification` on method 2, NoData end on method 3, dialect listener hash); admission policy undecided (no opt-in bit in `LogonRequestV2`), capture-unverified | same shared path |
| BGS services (46 descriptor-backed; 50 total after §E7) | Presence/Friends/Report v1/v2-legacy/UserManager/ClubMembership v1 implemented (in-memory membership state/settings/mentions) | Presence/Friends/Whisper/Notification/BlockList/Report v3/ClubMembership implemented; legacy notification v1 SendNotification/OnNotificationReceived implemented; ClubService/ClubListener implemented at proven bindings | 32 descriptor-backed G6 services have handlers or push senders; channel v2 + club membership + ClubService/ClubListener have in-memory backends; three ClubService and three legacy v1 method bindings remain unproven/ignored (§E7; G0 social RPCs are world-connection-only and out of Tavern scope) |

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

**Status (2026-12-26 third pass): structural work landed** (see Landed
table). Migration `0027` splits the single `v2_auth_tokens` table into
two kinds: `challenge` (session-bound at mint, account-unassigned until
the web login binds it, single-use, 5-minute TTL refreshed at bind) and
`cached` (30-day, revocable, account-bound, multi-use). `handle_logon`
now reads `logon_options.auth_token`: a valid cached token completes
authentication via `complete_authentication` (NoData response +
`OnLogonComplete` push); anything else falls through to the challenge
flow, whose mint is now persisted with the session binding.
`handle_generate_auth_token` rejects unauthenticated callers and mints
a persisted 32-byte cached token. `VerifyAuthToken` consumes with a
session check (a token minted for another session is rejected; legacy
`session_id IS NULL` rows stay consumable).

Remaining:

- Confirm the exact token format expected by the client with the capture
  (opaque bytes or JWT bytes both fit the proto; the current
  representation is hex text as bytes). Session-binding strictness is
  likewise a capture question — the check is permissive for unbound rows
  until the real flow is known.
- ~~Wire `revoke`/`revoke_account` into the events that should trigger
  them (password change, account management).~~ **Landed 2026-12-26**:
  `security::change_password` calls `v2_auth_tokens::revoke_account`, so a
  password change invalidates every cached v2 auth token (integration test
  covers mint → change → revoked). Account-management logout/delete flows
  do not exist yet and must call the same helper when added; the
  per-device `revoke(token)` caller is still remote-logout only, which the
  BGS protocol does not expose.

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
- ~~`e2379bb` binds the token only in `post_client_login` (the 1.13.2 JSON
  path).~~ The authenticator branch now carries the token:
  `pending_authenticators` stores `(account_id, Option<token>)` and
  `post_client_authenticator` binds it at DONE (2026-12-26 third pass).
  The web SRP path (`login.rs`), OAuth authorize path, and the `bnet.rs`
  launcher paths still do not bind — they have no token to carry until
  the challenge URL format is captured.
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

**Status (2026-12-26 second pass): shape fixes landed** (see Landed table).
`LogonQueueState`/`LogonQueueUpdateNotification` are in `bgs.proto`;
`queue_update_frame`/`queue_end_frame` encode per dialect (v2 notification
on method 2, NoData end on method 3, dialect listener hash everywhere);
`QueueEntry` carries the session id and `complete_authentication` matches
on it; frame shapes are unit-tested.

Remaining:

- Decide v2 queue admission policy (no opt-in bit in `LogonRequestV2`) and
  verify against the client capture.

### A4. AccountService v2

**Status (2026-12-26): complete** except the open REA/capture question
on `GetSignedAccountStateResponse.token` semantics (field left unset;
see the last-but-one gap below).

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

- ~~`handle_account_service` dispatches on `method_id` alone, not
  `(service_hash, method_id)`.~~ **Landed 2026-12-26**: dispatch and
  response arms are keyed on the service hash; unknown v2 methods get
  NoData. (No live collision exists today — v1 ids start at 13, v2 uses
  1/101/201/203 — but the arms were structurally crossable.)
- ~~Missing constants and handlers for 99 (1.60.1.70245+), 103-108.~~
  **Landed 2026-12-26**: all seven handlers with descriptor-verified
  message shapes (`GetAuthorizedData` 1.60.1.70245+ only; `OptIns`,
  `Restriction`, `SecurityStatusV2`, `CAIS`, `ParentalControl`,
  `GameAccountLinks` in both builds). Tavern has no data source for
  opt-ins/restrictions/CAIS/parental controls, so those return valid
  empty responses; `GetSecurityStatus` stays unset rather than guessing
  `false` for a 2FA account (REA question: does the client act on it
  during logon?).
- ~~`GetGameAccountInfoRequest` is not in `bgs.proto`; the handler ignores
  the request body.~~ **Landed 2026-12-26**: the message is in
  `bgs.proto` (`game_account = 1`, `GameAccountHandleV2`) and the handler
  resolves the requested handle, falling back to the first game account
  only when the request carries none or it does not resolve.
- ~~`GetSignedAccountStateResponse.token` is populated with `battle_tag`,
  which is not a signed state.~~ **Landed 2026-12-26**: the field is left
  unset (proto2-legal). A signed token would be speculative machinery —
  nothing proves the client validates one, and bgs-server holds no signing
  key. REA/capture question recorded: what does the client do with the
  token, if anything?
- ~~Populate `AccountInfo` from the account row where available~~
  **Landed 2026-12-26**: email, country (alpha-3), region (home/preferred/
  legal — the row does not distinguish), locale, birthdate, phone, and
  full name come from the account row; `default_currency`,
  `ratings_board_minimum_age`, and `flags` have no source and stay unset.
  Descriptor field 15 (`age_verification`) is not modeled; responses leave
  it unset.
- ~~`VariantV2` in `bgs.proto` should be a `oneof type` like the client's
  `bgs.protocol.v2.Variant`~~ **Landed 2026-12-26**: `oneof type` with the
  descriptor's field numbers 1-6; wire test
  (`variant_v2_oneof_keeps_descriptor_field_numbers`) pins the encoding.
  The v1 `Variant` stays a flat optional set (that is its 1.13.2 shape).

### A5. GameUtilities dispatch fixes

**Status (2026-12-26 second pass): all four items landed** (see Landed
table), except the capture question in the last item, which stays open.

- ~~`RegisterUtilities` (11) and `UnregisterUtilities` (12) belong to the
  **v1** `GameUtilities` (`0x3FC1274D`), added in 1.14.0. The current match
  arms key them to `GAME_UTILITIES_V2`.~~ Both arms now key on the v1 hash
  and use the 1.14.0 messages:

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

  The handler now returns `RegisterUtilitiesResponse { client_id = 1 }`
  (the old `ClientResponse`/`Param_ClientId` encoding is gone). Note the
  1.14.0 descriptor marks `UnregisterUtilities` as `NO_RESPONSE` — it is
  fire-and-forget, so the handler sends no frame (the old code sent an
  empty NoData frame).
- ~~v2 `GameUtilities` has only `ProcessTask` (1) and
  `GetAllValuesForAttribute` (2).~~ Method 2 is handled: an empty
  `GetAllValuesForAttributeResponse` is returned instead of falling
  through as unknown.
- ~~v1 `GameUtilities` keeps `GetAllValuesForAttribute` (10) from 1.14.0.~~
  Handled with the v1 response shape.
- Verify whether v2 realm commands arrive in `ProcessTaskRequest.attribute`
  or `.payload`. The handler now searches both lists (test fixture covers
  a command in `attribute` + address in `payload`); which list the real
  client populates stays capture-unverified.

### A6. Proto, hash constants, and build tuples

**Status (2026-12-26 third pass): all items landed** (see Landed table),
including the 1.60.1.71619 descriptor extraction.

- ~~Remove dead desktop constants~~ Done: `AUTHENTICATION_SERVICE`,
  `AUTHENTICATION_LISTENER`, `ACCOUNT_LISTENER`, the
  `authentication_service_v2_hash` test, and the dispatcher arm are gone.
- ~~Update stale comments~~ Done: the `service_hash.rs` header and the
  `bgs.proto` v1 `LogonResult` comment now state the dialect boundaries
  correctly (2.5.3/3.4.3/4.4.2/5.5.3 are v1; 1.15.9+/1.60.1/2.5.6+/5.5.4+
  are v2).
- ~~Add the v2 social/service hashes~~ Done: all ten hashes from
  `bgs-dialects.md` §social are constants with FNV-1a tests (verified
  against the descriptor names before asserting), and the dispatcher logs
  them as "known v2 service (not implemented)" instead of "unknown
  service".
- ~~Remove `LogonRequest` field 18 (`compatibility`)~~ Done; the proto now
  notes that fields 16/17 start in 1.14.0/1.14.4 and that no descriptor
  carries an 18.
- ~~Populate verified `realm_version()` tuples~~ Done: exact tuples for
  28 verified builds (build map + decompiler output names, including
  1.13.2-1.13.7, 1.14.0-1.14.4, 1.15.0-1.15.9, 1.60.1
  70009/70170/70245/70707, 5.5.3/5.5.4, 2.5.3/3.4.3/4.4.2). Unknown
  builds log a warning; v1 falls back to 1.13.2, v2 derives the 1.60.1
  tuple — never 1.13.2.
- ~~Reconcile the Forever pin~~ **Done 2026-12-26**: the live `_forever_`
  install (`~/.wine-prefixes/wow-classic/.../_forever_/Wow.exe`) reports
  **1.60.1.71619** — version string read from the binary, 81,781,968 bytes
  matching the management REA decode, install updated 2026-12-23. The pin
  stands. `wow-patcher`'s stale 71427 record was refreshed there
  (`24d3039`). All four live installs in the wine prefix now have exact
  realm tuples read from their binaries (1.15.9.71313 Classic Era,
  2.5.6.71321 BC Anniversary, 5.5.4.71317 MoP Classic, 1.60.1.71619
  Forever — 32 builds total).
- ~~Extract descriptors for 1.60.1.71619 to confirm the v2 service/method
  set (the realm tuple no longer blocks on it).~~ **Done 2026-12-26**:
  `protobuf_decompiler` ran against the live binary (137 protos,
  `output/1.60.1.71619.windows-win64/`, gitignored there). Verification:
  every v2 file tavern implements is byte-identical to 1.60.1.70245
  modulo the decompiler's source header — authentication service/listener/
  types, account types, game account handle, attribute types (the v2
  `Variant` oneof), game utilities, and all social services; the account
  service rpc/id block is identical. All eleven v2 service hashes tavern
  uses recompute from the descriptor names embedded in 71619 (account
  `0x22DC2464`, auth `0xC02F8216`, auth listener `0x9DA8116B`, game
  utilities `0x5DBB51C2`, the seven social hashes, block-list/report).
  No session service in the tree (desktop-only, as designed) and no v1
  account/auth/game-utilities services — 71619 is v2-only for tavern's
  dispatch surface.

## B. v2 desktop app (P1)

The desktop app shares the v2 auth path (A1-A3) and uses the v1 account hash
`0x62DA0891`. Its `SessionService` implementation was incomplete and the
proto did not match the bna 2.50.6 schemas
(`bgs/low/pb/client/api/client/v2/session_service.proto`,
`session_types.proto`, `session_listener.proto`).

**Status (2026-12-26): B1 and B2 landed** (`26d80a5`). The acceptance run
(bna 2.50.6 live client) remains — it is D2 step 5 and needs the capture
rig. Open capture questions: the meaning of `SessionCreatedNotification.
status` and `SessionDestroyedNotification.status_details` (left unset —
no proven values), whether `SessionKey.expiration_s` must be populated,
and whether `MarkSessionAlive` should extend server-side expiry (not
implemented).

### B1. SessionService proto and handlers

Replace the tavern-invented session messages with the bna 2.50.6 definitions:

- ~~`CreateSessionRequest` field 1 is `account.v2.GameAccountHandle` (varint
  `id`/`title_id`), not the v1 fixed32 `GameAccountHandle`; field 2 is
  `CreateOptions { string mac_address = 1; }`, not `SessionOptions`.~~
  **Landed 2026-12-26**.
- ~~`CreateSessionResponse` uses `SessionId` with field 2 as
  `GameAccountHandleV2`, and `SessionVariables` with
  `creation_timeout_s = 1`, `recommended_mark_alive_interval_s = 2`,
  `max_mark_alive_interval_s = 3` (not `keep_alive_interval`/`idle_timeout`).~~
  **Landed 2026-12-26**. The timing variables are Tavern policy values
  (30/60/120 s) — the descriptor carries no defaults.
- ~~`RestoreSessionRequest` is `{1 identity: account.v2.Identity,
  2 session_key: bytes, 3 options: RestoreOptions, 4 state_options:
  StateOptions}`. The current handler decodes the body as `SessionId`, which
  is wrong. `RestoreSessionResponse` is `{1 session_id, 2 variables}`.~~
  **Landed 2026-12-26**: the handler decodes the real request and looks the
  session up by the presented session key
  (`bgs_sessions::find_valid_by_session_key`). The desktop request carries
  no SSO id, so the key issued in `OnSessionCreated` is the restore
  credential — Tavern policy, not a proven client behavior. Missing or
  invalid keys get a status-1 response (previously: silence).
- ~~`DestroySession` must return a `NoData` response frame; it currently
  returns an empty frame list.~~ **Landed 2026-12-26**.
- ~~Add `GetSignedSessionState` (4), `GetSessionState` (5), and
  `MarkSessionAlive` (6) with their request/response messages.~~
  **Landed 2026-12-26**: `signed_token` left unset (same REA principle as
  the account-side signed state); `GetSessionState` populates `session_id`
  and leaves billing/constraint unset (no Tavern source);
  `MarkSessionAlive` returns NoData without extending expiry.
- ~~Delete `UpdateSessionRequest`; it is not in the v2 descriptor.~~
  **Landed 2026-12-26** (with `SessionOptions`).

### B2. SessionListener pushes

Register method IDs and notification messages from `session_listener.proto`:

| Method | Name |
| --- | --- |
| 1 | `OnSessionCreated` (`SessionCreatedNotification`) |
| 2 | `OnSessionDestroyed` (`SessionDestroyedNotification`) |
| 4 | `OnSessionGameTimeWarning` (`SessionGameTimeWarningNotification`) |
| 5 | `OnSessionQueueUpdated` (`SessionQueueUpdatedNotification`) |
| 6 | `OnSessionQueueEnd` (`SessionQueueEndNotification`) |

~~Push `OnSessionCreated` after `CreateSession`/`RestoreSession` and
`OnSessionDestroyed` after `DestroySession` on hash `0xBCA72135`.
`SESSION_LISTENER_V2` is currently grouped with "known v1 service (not
implemented)" and returns empty.~~ **Landed 2026-12-26**: the pushes ride
the response path (response frame + listener frame, same pattern as
`OnLogonComplete`), and `SESSION_LISTENER_V2` has its own dispatch arm
(mislabeled as a v1 service before). **Landed 2026-12-28**: a queued
desktop restore is notified through `OnSessionQueueUpdated`/
`OnSessionQueueEnd` (methods 5/6) and completes on dequeue with the
deferred `RestoreSessionResponse` + `OnSessionCreated` — REA evidence:
bna `BattleNetSessions::RegisterServices` (`FUN_1033ff60`) registers
session-queue lambdas for `SessionQueueUpdatedNotification`/
`SessionQueueEndNotification` via `FUN_10995a20`'s dispatch table
(`0xBCA72135` methods 5/6, routing keys `0xc0000005`/`0xc0000006`), so
the desktop session queue is separate from the logon queue on
`AuthenticationListener`. Method 4 (`OnSessionGameTimeWarning`) is still
never emitted (no game-time source).

Acceptance: bna 2.50.6 logs in, receives `LogonCompleteNotification`, creates
or restores a session with the v2 shapes, receives `OnSessionCreated`, and
cleanly destroys it. **Pending** — D2 step 5 (live capture rig).

## C. v1 and 1.14.x line (P1)

### C1. AccountService 45/46 (1.14.4+)

**Status (2026-12-26): landed** (`999accb`), including the wrapper-shape
fixes. Open capture question: whether the client treats an unset
`restriction_info` (method 46) as "no restrictions".

`GetAccountInfo` (45) and `GetAccountPlatformRestrictions` (46) exist in
1.14.4 and the later v1 builds (descriptor-verified in 1.15.0–1.15.3,
1.15.8, 3.4.3, 4.4.2, 5.5.3); 1.13.2-1.14.3 do not have them. Tavern's
handler fell through to "unknown" and returned an empty response. Both
method IDs and handlers are in, using the 1.14.4/51829 descriptor shapes
(`GetAccountInfoRequest { account_id = 1 }`,
`GetAccountInfoResponse { account_info = 1 }`,
`GetAccountPlatformRestrictionsRequest { account_id = 1 }`,
`GetAccountPlatformRestrictionsResponse { restriction_info = 1 }`).

Also fixed the v1 AccountService wrapper shapes that the 1.13.2+ client
calls:

- ~~`GetGameTimeRemainingInfoResponse` field 1 is a
  `GameTimeRemainingInfo` message (`minutes_remaining = 1`,
  `parental_daily_minutes_remaining = 2`,
  `parental_weekly_minutes_remaining = 3`), not scalar fields at the top
  level.~~ **Landed 2026-12-26** (1.13.2 and 1.14.4 descriptors agree).
- ~~`GetGameSessionInfoResponse` is `{ session_info = 2: GameSessionInfo
  }`; the handler currently sends `GameSessionInfo` directly.~~ **Landed
  2026-12-26**: the wrapper is in, `GameSessionInfo` carries the real
  descriptor shape (1.13.2 fields 3-9, 1.14.4 adds platform_id/igr_paid),
  and the fabricated `session_count` is gone. Tavern has no session-data
  source, so the info is present but empty.
- ~~Add `GetGameSessionInfo` response wrapper and the missing v1 methods
  15 (`IsIgrAddress`) and 35/37/44 behavior where the client expects real
  data or a valid empty response.~~ **Landed 2026-12-26**: 15 returns
  NoData (1.13.2-1.14.3 only; dropped in 1.14.4); 35/37/44 are explicit
  typed empty responses (no CAIS/authorized-data/signed-state source in
  Tavern; 37/44 reuse the field-identical v2 messages).

### C2. Resources 2 GetTitleIcons (1.14.4+)

**Status (2026-12-26): landed** (`999accb`). `Resources` (`0xECBE75BA`)
left the "known v1 service" arm; `GetTitleIcons` (2, 1.14.4+ — verified
absent from 1.13.2/1.14.3) returns an empty title-icon list
(`GetTitleIconsResponse { repeated title_icon_content_handles = 1 }`,
`TitleIconContentHandle`/`ContentHandle` modeled from
content_handle_types.proto). `GetContentHandle` (1) landed with E3 item 5
(decodes `ContentHandleRequest`, returns an empty `ContentHandle`).

### C3. Auth method removals are benign (document only)

**Status (2026-12-26): documented** (`999accb`).
`docs/bgs-protocol-versions.md` now states that the 1.14.4+ removals
need no handler removal — the arms simply never fire — and that session
restore moves to VerifyWebCredentials (7)/GenerateWebCredentials (8).
Re-verified against the 1.15.8.64272, 3.4.3.53788, and 5.5.3.66290
`authentication_service.proto` outputs (no GenerateSSOToken/ModuleNotify/
SelectGameAccount_DEPRECATED).

### C4. WPP and management coordination

- WPP (`wpp-patches` branch) registers 1.14.4.51829, 1.15.1.53181,
  1.15.9.69722, 1.60.1.70245, and 5.5.4.70032, and has dedicated opcode
  modules for 69722, 70032, and 70245 (per `bgs-dialects.md`). Register the
  pinned Forever build 1.60.1.71619 and verify it against the 70245 table.
  **Done 2026-12-26 (pending commit)**: 71619 registered in
  `ClientVersionBuild.cs`/`ClientVersion.cs`/`Opcodes.cs`/`UpdateFields.cs`,
  mapped to the RE-derived `V1_60_1_70245` opcode module (721 SMSG names);
  descriptor identity vs 70245 was proven in the §A extraction. The edits
  sit in the working tree on top of the in-progress RE-generation pass and
  are deliberately uncommitted — they land with that pass. **Mismatch
  found 2026-12-26:** the 71619 binary moved its high-range SMSG dispatch
  one composite channel up (see next item), so the 70245 0x46xxxx values
  are wrong for 71619 and must not be relied on until a 71619 table is
  derived.
- `V1_60_1_69876` uses a guessed opcode table and handlers fall back to
  `V12_0_0_65390`; binary-verify the 1.60.1 table. **Partially verified
  2026-12-26** — no new REA session needed: the existing decoded-70245
  dispatch extraction (management `1.60.1/70245/reference/`, 910 cases,
  100% handler bindings, Eidolon bypassed via `deid_static`) was
  cross-checked against the module. The **0x46 SMSG space (721 entries)
  matches exactly** in both directions, and naming is value-based
  (`gen_named.py`), so the match is independent confirmation; the 189
  unnamed binary cases appear nowhere in the module (no false claims).
  The 70245 and 69876 modules are identical on this set.
  **71619 opcode-space check (2026-12-26):** the pinned Forever binary
  (`_forever_/Wow.exe` SHA-256
  `5cda28855d7bed2f5668f3b40e2c201aa4a725b764b2f3f16189a2316c9fcb59`,
  Eidolon-decoded image SHA-256
  `8c00f90c1a1142ea011d07238172e8299e0987cc39540995d88599cc36fae795`)
  has high-range SMSG dispatch base `0x470000`, range `0x38E` (911
  distinct slots), table `0x14067a92c`, switch prologue `0x14066c120`
  (`add r9d, 0xFFB90000; cmp r9d, 0x38E`). Case index 1 (`0x470001`)
  builds the `SMSG_AUTH_RESPONSE` payload (uint32 result + success/queue
  bits) matching the 70245 name mapping. This matches management's
  independently decoded 71346 result (base `0x470000`, 911 slots) and
  differs from 70245's documented base `0x460000` / 910 slots. Therefore
  the current 71619 -> `V1_60_1_70245` opcode registration (0x46xxxx
  values) matches **zero** 71619 high-range SMSG opcodes; a 71619 table
  must be reconstructed from the binary case→builder map, not by a
  mechanical `+0x10000` shift. Index checks confirm both 70245 and
  V12_1_7.71138 have different orders: `SMSG_SPELL_VISUAL_LOAD_SCREEN`
  (three uint32 + one bit reads) is 71619 index `0x70` matching 70245
  (V12_1_7 has `0x71`), while `SMSG_RAID_DIFFICULTY_SET` (uint32 +
  uint16 reads) is 71619 index `0x259` (70245 `0x257`, V12_1_7 `0x25b`),
  and V12_1_7 only matches 97/720 70245 indices.
  The 71619 binary has 25 SMSG dispatch switches totaling 1675 slots at
  channels `47,48,4b,4c,4d,4e,4f,51,53,55,56,57,58,59,5a,5b,5c,60,61,62,
  65,66,67,69,6a` (table/switch evidence recorded by the extraction
  above); the `V1_60_1_69876` guessed non-0x46 channels include 10 not
  present in 71619 (`46,4a,50,52,54,5d,5f,64,68,6b`) and omit 9 present
  (`48,4e,4f,51,53,5c,62,67,6a`), and the current 71619 mapping
  (`V1_60_1_70245`) has only channel `0x46` SMSG entries plus an empty
  CMSG table. **Blocked without an additional name source
  (2026-12-26):** the binary carries no opcode-name strings or usable
  packet RTTI (the `WowGetRawTypeName<...>` literals are generic
  reflection/Jam type names, not opcodes and have no direct pointer
  table); WPP's active handler set across core + `V12_0_0_65390` +
  `V1_60_1_69876` covers only 417 of the 1407 `V1_60_1_69876` server
  names (217 of 721 in the 0x46 channel), so read-sequence matching
  against WPP handlers cannot recover the full 911-slot 71619 table.
  Finishing the reconstruction needs either a decoded 1.60.1.70245 or
  12.1.7 reference image to align builders against, or a separate
  client-side naming source. **Still open:** the ~1711 non-0x46 entries
  (CMSG 0x3E/0x3F/0x42/0x44/0x2D/0x2F, SMSG 0x4C/0x52/0x5F/0x65/0x66/
  0x68) have no RE coverage, the 71619 name mapping (the RE
  case→builder map is extracted; both 70245 and V12_1_7 orderings are
  wrong), and the `V12_0_0_65390` handler fallback is unverified at the
  handler level. Boundaries recorded in the module header comment (WPP
  `8380f1b6f`) and the 70245 index cross-check note (management,
  local-only); WPP working-tree edits stay uncommitted. **Fallback if no
  reference image is available:** usage-based naming is acceptable only
  as an evidence-labeled inference layer, not as an authoritative WPP
  table — structural builder/sender read signatures plus consumer/emitter
  context, with promotion only when two independent signals agree and
  unknown slots left raw (`0x47xxxx`) for hex fallback. Never feed
  guessed names to stateful parsers without a capture or a second
  binary; the current 71619 -> 70245 mapping must not be relied on.
- ~~Dedicated `V1_14_2_42597` and `V1_14_3_49821` modules are still needed.~~
  **Done**: both modules exist and are wired (`9d696369d` binary-verified
  42597 table, `4c22275f1` binary-aligned 49821 table); the plan item was
  stale.
- ~~The only Battle.net parser is a bit-packed legacy decoder; a protobuf
  BGS decoder is required.~~ **Done 2026-12-26** (`97d4288bc`, pushed to
  `fork/wpp-patches`): `BgsFrameHandler` decodes the Classic BGS frame
  (2-byte BE header length + `bgs.protocol.Header` + body) with a
  `(service hash, method id)` → request/response parser map over tavern's
  descriptor-verified proto (copied into `WowPacketParser.Proto/Protos/`),
  request/response selected by `Header.is_response`, hex fallback for
  unverified services. `BattlenetHandler` routes Classic/MoP-Classic/Forever
  builds to it; the legacy BNB path is untouched. 12 round-trip tests; full
  suite 9478 pass. The capture-side question (how a sniffer tags BGS
  connections in the sniff format) stays open with §D2.
- ~~`fix/1.13`, `fix/1.14`, and `fix/shared-fixes` duplicate the same
  patches; merge `fix/shared-fixes` first and rebase.~~ **Resolved**: none
  of those branches exist locally or on the fork anymore (fork has `master`
  and `wpp-patches` only); nothing to merge or rebase.
- ~~Push `master` and `wpp-patches` to `origin`.~~ **Resolved as scoped**:
  `origin` is TrinityCore upstream (not pushable); the working remote is
  `fork` (wowemulation-dev). `wpp-patches` is pushed through `97d4288bc`.
  Local `master` has diverged from `fork/master` (7563 commits) and is not
  part of the workflow — left alone.
- ~~Split `management/.../1.14.4/51829/index.md` into `coverage-state.md`,
  `opcode-space.md`, and `file-formats-map.md`.~~ **Done 2026-12-26**
  (management `3b8f5d77`, local-only repo): split like the sibling 1.14.x
  builds; content preserved verbatim except cross-reference fixes for the
  split; `mado check` clean.

## D. Verification

### D1. Regression harness

- Add Rust tests for v2 `LogonRequestV2` decode, `OnExternalChallenge`
  encoding, `VerifyAuthToken`, `GenerateAuthToken`, cached-token logon,
  `LogonCompleteNotification`/`LogonRecord`, `ProcessTask`, v2 queue
  notifications, and v2 AccountService methods. Landed so far: queue
  notification frame shapes, `ProcessTask` payload extraction, realm
  tuples, social hashes (`315a34c`), plus the wrapper/oneof/wire tests
  from the C and B chunks. The token-flow tests are DB-dependent — the
  synthetic v2 client below now covers them end to end (challenge,
  cached re-logon, desktop session); the manual psql recipe stays in
  `docs/testing.md` §6.5.
- ~~Extend `load-test/bgs-client.py` with v2 game-client and desktop
  flows.~~ **Done 2026-12-26**: `bgs_pb2.py` regenerated from the current
  proto (protobuf runtime 7.37.1 in `uv.lock`); new flows `v2logon`
  (challenge logon with the mirrored web-login leg + v2 AccountService
  queries), `v2full` (GenerateAuthToken + cached re-logon), `desktop`
  (CreateSession/DestroySession with the listener pushes), and
  `desktoprestore` (RestoreSession with the issued key). The broken v1
  `restore` flow is dropped — no v1 client has a session service; restore
  is a desktop operation and `desktoprestore` exercises the real bna
  shape. All four flows live-verified against the local stack, which
  also surfaced two server fixes: `complete_authentication` now loads
  the account battle tag and persists the v2 restorable session row
  (the `bgs_sessions` insert previously lived only in the v1
  GenerateSSOToken path, so `find_valid_by_session_key` had nothing to
  find).
- ~~Extend `docs/testing.md` and `docs/client-testing.md` with the v2 flow
  assertions and the capture checklist.~~ **Done 2026-12-26**: testing.md
  gained a test-layers index, §6.5 v2 coverage (incl. the manual token
  inspection recipe), and the corrected QA gates; client-testing.md gained
  §9 (live-install inventory, D2 run order, capture checklist).

### D2. Live captures

In order:

1. **Synthetic v2 client** over WebSocket (and TCP) for A1-A5 and B.
   Each step asserts the exact frame bytes.
2. **Real 1.13.2 client**: unchanged baseline; must keep passing.
3. **Real 1.15.9 client**: first v2 build; confirms the dialect boundary at
   1.15.9.69722 and the browser leg / post-TLS framing. The installed
   `_classic_era_` build is 1.15.9.71313.
4. **Real 1.60.1 (Forever) client**: full login -> realm list -> realm join
   handoff over raw TCP 1119; verify the v2 logon frames, token flow, and
   `ProcessTask`. Capture per `v2-capture-run.md`. The installed
   `_forever_` build is 1.60.1.71619.
5. **Real bna 2.50.6 desktop client**: logon + session flow over WebSocket.
6. **1.60.1.71619** (the installed Forever build) and **5.5.4.70032**:
   confirm the same v2 service/method set and realm tuples.
   **Descriptor half done 2026-12-26**: 71619 extracted and verified
   identical to 70245 for every service tavern implements (§A6); the
   realm tuple for 71619 is already in the table. 70032 was
   descriptor-verified earlier. Live-client confirmation remains part of
   the postponed capture runs.

The installed builds (71313/71619/71317) are newer than the
descriptor-verified ones (69722/70245/70032); inventory, run order, and
the capture checklist live in `docs/client-testing.md` §9.

### D3. Documentation refresh

- `docs/bgs-protocol-versions.md`, `docs/protocol-overview.md`,
  `docs/architecture.md`, `docs/client-testing.md`, `docs/testing.md`,
  `docs/test-data.md`, `docs/plan.md`, `README.md`, and `AGENTS.md` were
  aligned with this plan on 2026-12-26.
- Update their status tables, gap lists, and source references after the
  fixes land. **2026-12-26:** `docs/bgs-protocol-versions.md`
  implementation status refreshed after §E7 (all 50 services, binary-only
  bindings, capture-gated items, WPP/F7 cleanup).
- Update `management/src/reverse-engineering/wow-classic/bgs-dialects.md`
  with the v2 queue notification shape, account request fields, and session
  service facts once verified.

## E. Full service coverage (all clients and desktop tools)

**Status (2026-12-28): E1-E7 landed; E4 behavioral depth landed for
Channel v2, ClubMembership, and ClubService/ClubListener.** Source of
truth:
[`docs/bgs-service-map.md`](../docs/bgs-service-map.md) — 7 generations
(35 descriptor trees), 50 BGS services (46 descriptor-backed + 4
binary-only), 992 package-qualified messages in the union (650 distinct
BGS simple names); Tavern's `bgs.proto` has 779 messages and covers
650/650 client BGS message names. Provider-less desktop surfaces (voice,
social network, publication, diag query) return empty state.

**Scope (2026-12-26):** only network services on Battle.net / Blizzard
domains — `battle.net`, `blizzard.com`, and their Chinese domain variants
(`battlenet.com.cn`, `blizzard.cn`, `blzstatic.cn`). Out of scope:

- local-only services: `bna.rpc` (desktop app UI/core IPC) and the Agent
  loopback HTTP API (`127.0.0.1`);
- Ribbit API / TACT/CDN content delivery: already implemented in cascette-rs
  (`cascette-ribbit` and the NGDP/BLTE/CDN-index/CASC crates), not Tavern's
  job.

Tavern must serve every remaining remote service the clients and tools speak
to:

- game clients, all generations (G0-G5: v1 1.13.2-1.15.8/2.5.3/3.4.3/
  4.4.2/5.5.3, v2 1.15.9/1.60.1.x/2.5.6/5.5.4) — 18-20 BGS services each,
  in-client login portal, account web, OAuth;
- bna desktop app (G6) — 32 BGS services, OAuth/token exchange, Nydus web
  API, Blizzard API entitlement, telemetry;
- agent (2.42.2.9922) — no BGS services; its remaining remote services are
  Nydus/telemetry (TACT/CDN is out of scope, cascette-rs).

Coverage today: 50 BGS services implemented (46 descriptor-backed + 4
binary-only), 0 known-not-implemented, 0 missing constants; E5 remote
endpoint stubs (Nydus, entitlement, telemetry, CN hosts) landed — see §E5;
store/shop remains optional.

### E1. Service registry — all 46 BGS service hashes — landed 2026-12-26

- Added the 13 missing `service_hash.rs` constants with FNV-1a tests:
  `REPORT_SERVICE_V2_LEGACY` (`bnet.protocol.report.v2.ReportService`,
  `0x3A4218FB`, all v1 game builds) and the 12 desktop-only bna services
  (`CHANNEL_SERVICE_V2` `0x798D39D1`, `CHANNEL_LISTENER_V2` `0x1AE52686`,
  `CHANNEL_MEMBERSHIP_SERVICE_V2` `0x7E525E99`,
  `CHANNEL_MEMBERSHIP_LISTENER_V2` `0x018007BE`,
  `SOCIAL_NETWORK_SERVICE_V2` `0x4D9BC79B`,
  `SOCIAL_NETWORK_LISTENER_V2` `0x4E04F430`, `VOICE_SERVICE_V2` `0x4FBC6B97`,
  `RECENT_PLAYERS_SERVICE_V2` `0xDD1CE7C2`,
  `RECENT_PLAYERS_LISTENER_V2` `0xC20832AF`, `DIAG_SERVICE_V2` `0xB96F5297`,
  `PUBLICATION_LISTENER_V2` `0x9E8758D9`,
  `NOTIFICATION_LISTENER_V2` `0x2362BECD`).
- Dispatch: report.v2 joins the known-v1 arm; the 12 desktop-only services
  have a "known v2 desktop service (not implemented)" arm. No BGS service
  reaches the "unknown service" warn any more.
- Docs updated: `docs/bgs-service-map.md` matrix and
  `docs/branch-verification.md` §6.

### E2. Full BGS proto message coverage — landed 2026-12-26

- All client BGS message names are covered: **650/650** (the verifier's
  message-coverage gate reports missing: 0). The final slice imported 225
  BGS messages plus 13 enums from the client descriptor union: remaining
  club.v1 request/stream/notification/range/role types, legacy channel.v1,
  account.v1/v2, authentication.v1, game_utilities.v1, challenge.v1,
  notification.v1, config, profanity, and BGS option messages. Google
  protobuf descriptor imports (`google.protobuf.*`, 35 simple names) are
  excluded as non-BGS schema.
- `bgs.proto` now has 779 messages (including V-number collision aliases);
  message shapes choose the max-field descriptor variant; verifier:
  779 exact-match, 0 non-exact, 0 unexpected after the §E7 shape audit.
- Naming/conventions: `V2`/`V3`/... suffixes for successive simple-name
  collisions; nested client messages are emitted top-level (name-based
  verification); new enum value identifiers that would collide are
  prefixed while numeric wire values are preserved.

### E3. Game-client service implementations

All 50 BGS services now have a handler or push sender. All five items
landed 2026-12-26; method tables are in `docs/bgs-service-map.md`:

1. ~~Presence v2 (`PresenceService`/`PresenceListener`, G4-G6) — required by
   the desktop/bna login state machine
   (`management/.../presence-service-stubs.md`).~~ **Landed 2026-12-26**:
   20 presence.v2 messages + 2 enums in `bgs.proto`; `PresenceService`
   handlers (BatchSubscribe 3, BatchUnsubscribe 4, Query 5, Update 6) with
   in-memory per-account field storage plus subscriber push
   (`OnPresenceStateUpdated` on `0xF4729709` method 1); BatchSubscribe now
   returns the initial `OnPresenceStateUpdated` snapshot for subscribed
   accounts with stored fields (no notification when none have state);
   tests; verifier covers the new constants.
2. ~~Friends v1 (G0-G3) and v2 (G4-G6), `FriendsNotify`/`FriendsListener`.~~
   **Friends v2 landed 2026-12-26**: 51 friends.v2 messages + FriendLevel
   enum; `FriendsService` handlers 1-18 (invitations, friends, state,
   labels) with in-memory per-account state and `FriendsListener` pushes
   1-10; tests. **Friends v1 landed 2026-12-26**: 30 friends.v1 messages
   (including `InvitationParams` and `Role`), `bgs.protocol.Identity`
   restored to the entity shape (the account.v2 desktop identity is now
   `IdentityV2`); `FriendsService` handlers 1-14 (subscribe, invitations,
   friend list, view/update/remove, create friendship) and `FriendsNotify`
   pushes 1-7 on `0x6F259A13` with in-memory v1 state. **Shared social
   graph landed 2026-12-26:** v1/v2 friendship adds and removes mirror
   into both views, and attribute updates convert between the v1 flat
   `Variant` and v2 `VariantV2` oneof where the value types overlap;
   per-dialect-only fields (v1 role/privileges, v2 level/note/title/labels)
   stay per-dialect. Cross-version test covers create/update/remove; tests.
3. ~~Whisper v2~~ **landed 2026-12-26**: 25 messages (whisper.v2 service
   and listener, plus shared MessageId/ExternalMessageId/GetEventOptions/
   ViewMarker/Embed* types and TypingIndicator/MessageOrigin/EventOrder/
   ExternalMessagePlatform/WhisperType enums); `WhisperService` handlers
   1-7 (subscribe, send, history, advance view/clear time, typing
   indicator) with in-memory history and view markers; `WhisperListener`
   pushes 1-6 on `0x62615E21`. Open questions: `GetEventOptions`
   fetch_from/fetch_until are compared against `MessageId.epoch` seconds
   (descriptor gives no clock unit); `OnWhisperEcho` is not pushed
   (multi-device origin unproven; `SendWhisperResponse` carries the
   whisper); `WhisperNotification.target_game_account` and
   `WhisperView.target_battle_tag`/`last_message_time` stay unset.
   **Notification v2 landed 2026-12-26**: 5 messages (Filter,
   SendNotificationOptions/Request, Notification,
   NotificationReceivedNotification); `NotificationService` SendNotification
   builds the notification from the session identity and delivers it to the
   target's active session on `NotificationListener` (`0x2362BECD`,
   method 1), gated on no subscription (the listener has no subscribe RPC);
   bna 2.50.6's deprecated `Filter.deprecated_handle = 2` is omitted (absent
   from the live 2.54.2 and all v2 game builds).
   **BlockList v1 landed 2026-12-26**: 13 messages; `BlockListService`
   handlers 1-7 (subscribe/unsubscribe, get state, block/unblock, session
   block, PassExternalBlockList acknowledges with no external provider) with
   in-memory per-account persistent blocks plus per-session temporary blocks
   (cleared on disconnect; subscribe/friends/whisper subscriptions also
   cleaned up); `BlockListListener` pushes 1-2 on `0xB5DD8A75`.
   **Report v1/v2-legacy/v3 landed 2026-12-26**: 20 messages (v1 Report/
   ReportType and 7 report-kind messages, v2 UserOptions/ClubOptions/
   EntityOptions/ReportItem and SubmitReportRequestV2, v3 UserOptionsV2/
   ClubOptionsV2/EntityOptionsV2 and SubmitReportRequestV3);
   `ReportService` v1 (`0x7CAF61C9`, SendReport 1 / SubmitReport 2), v2
   legacy (`0x3A4218FB`, SubmitReport 1) and v3 (`0xC341E463`,
   SubmitReport 1) decode the client request shapes, log the payload, and
   acknowledge with NoData. v2 legacy uses the 1.14+ shape
   (entity_options = 20; 1.13.x program = 3 ignored); v3 enums are omitted
   because fields carry realized_enum uint32 values and the value names
   collide with the v2 enums.
   **UserManager v1 landed 2026-12-26**: 13 messages (V2/V3/V4 suffixes
   for SubscribeRequest/Response, UnsubscribeRequest, BlockedPlayer,
   BlockPlayerRequest/UnblockPlayerRequest and the blocked-player
   notifications that collide with block_list); `UserManagerService`
   handlers Subscribe 1, AddRecentPlayers 10, ClearRecentPlayers 11,
   BlockPlayer 20, UnblockPlayer 21, BlockPlayerForSession 40, Unsubscribe
   51 with in-memory recent/blocked lists plus session-scoped blocks;
   `UserManagerNotify` pushes 1/2/11/12 on `0xBC872C22`. Open questions:
   ClearRecentPlayers ignores the program filter (no descriptor mapping to
   `RecentPlayer.program`); blocked-player notifications leave
   `game_account_id`/`account_id` unset. E3 item 3 complete.
4. ~~Presence v1 (G0-G3)~~ **landed 2026-12-26**: 19 messages (v1
   FieldKey/Field/FieldOperation/PresenceState/ChannelState/
   RichPresenceLocalizationKey, OperationType enum, request/response
   suffixes V2/V4, listener SubscribeNotification/StateChangedNotification);
   PresenceService handlers 1/2/3/4/5/7/8/9 (Ownership 5 acknowledges with
   no arbitration; SubscribeNotification 7 treated as subscribe + snapshot;
   BatchSubscribe 8 registers all entities, reports no failures, and
   returns one OnSubscribe snapshot covering every requested entity) with
   in-memory per-entity fields and per-session subscriptions;
   PresenceListener pushes OnSubscribe 1 and OnStateChanged 2 on
   `0x890AB85F`. Open questions: `subscriber_program` stays unset.
   **Diag, Publication, Voice landed 2026-12-26**: 17 messages and
   VoiceJoinType/VoiceMuteReason/VoiceProviderVersion enums (QueryRequest/
   QueryResponse suffixed V3 for diag, FilterV2/SubscribeResultV2 for
   publication); DiagService (`0xB96F5297`) GetVar 1 / SetVar 2 / Query 3
   with in-memory variables and empty Query results; VoiceService
   (`0x4FBC6B97`) CreateLoginCredentials 1 / CreateChannelSttToken 2
   acknowledge with empty responses (no voice/STT provider configured);
   PublicationListener (`0x9E8758D9`) messages defined and inbound frames
   ignored (no publication source).
   **SocialNetwork v2 and RecentPlayers v1 landed 2026-12-26**: 23
   messages + FacebookProfilePictureType enum (V2/V5 suffixes for
   RecentPlayers collisions); SocialNetworkService (`0x4D9BC79B`) 1-4
   acknowledge without a Facebook integration (AuthCode/Settings empty,
   BnetFriends NoData, AccountLinkStatus `account_linked = false`),
   SocialNetworkListener (`0x4E04F430`) inbound ignored; RecentPlayersService
   (`0xDD1CE7C2`) 1-5 with in-memory per-account lists and program-filtered
   clear, RecentPlayersListener pushes 1-2 on `0xC20832AF`, disconnect
   cleanup extended.
   **ClubMembership v1 landed 2026-12-26**: 40-message transitive closure
   of the service, listener and club types + 4 enums (PrivacyLevel,
   VisibilityLevel, ClubRemovedReason, InvitationRemovedReason); shapes
   follow 1.60.1.71619 except MemberId keeps the 1.15.8/bna superset;
   colliding names use V3/V5/V6 suffixes; `ClubMembershipService`
   (`0x94B94786`) handlers 1-7 return empty ClubMembershipState / no
   stream mentions / NoData; `ClubMembershipListener` (`0x2B34597B`)
   messages are defined and inbound frames are ignored (no club backend or
   outgoing pushes).
   **Channel v2 landed 2026-12-26**: 73 new messages + RoleState +
   ChannelRemovedReason/PrivacyLevelV2 enums (82-message closure of the
   four services, reusing 9 existing shared messages); colliding names use
   next free V-number suffixes (including V6/V7/V8 for subscribe requests and
   responses across channel and channel_membership packages);
   `ChannelService` (`0x798D39D1`) handlers 2-70 return empty GetChannel/
   GetPublicChannelTypes/Subscribe/GetJoinVoiceToken responses and NoData
   for mutations, `ChannelListener` (`0x1AE52686`) inbound ignored;
   `ChannelMembershipService` (`0x7E525E99`) 1-3 return empty
   ChannelMembershipState/NoData, `ChannelMembershipListener` (`0x018007BE`)
   initial handlers returned empty responses; in-memory channel/member/
   message/invitation/role/suggestion state and listener pushes landed in
   the E4 behavioral-depth slice. Full club/channel message coverage
   beyond the service closures landed in E2.
5. ~~Close method-level gaps in implemented services~~ **landed
   2026-12-26**: ConnectionService Bind (2) returns an empty BindResponse
   and Encrypt (6) returns NoData (`EncryptRequest` added); Resources
   GetContentHandle (1) decodes `ContentHandleRequest` and returns an empty
   `ContentHandle` (no content-handle source); v1 AccountService
   Subscribe (25) / Unsubscribe (26) have explicit NoData arms (empty
   SubscriptionUpdateResponse is wire-identical to NoData).

Stateful backends are needed for friends, presence, whispers, notifications,
block lists, clubs/channels, reports, and recent players — decide data model
and storage per service before implementing.

### E4. Desktop app (bna) service parity

- All 32 descriptor-backed G6 BGS services: every service now has a Tavern
  handler or push sender (E1-E3); four binary-only G6 services are listed
  in §E7 (follow the §E7 REA gate for any behavioral-depth change);
  **Channel v2 behavioral depth landed 2026-12-26**: in-memory channels
  keyed by ChannelId.id, members, messages, channel
  and membership subscriptions, invitations, roles, member attributes,
  suggestions; ChannelListener/ChannelMembershipListener pushes; disconnect
  cleanup extended. **ClubMembership behavioral depth landed 2026-12-26**:
  in-memory clubs/members/invitations seeded in state, per-account shared
  settings and mention view markers, per-account stream mentions with
  filtering/order/limit, RemoveStreamMentions and
  AdvanceStreamMentionViewTime pushes, ClubMembershipListener
  notifications for settings/mention changes on subscribed sessions;
  disconnect cleanup extended. RecentPlayers keeps in-memory per-account
  lists with program-filtered clear and listener pushes; Diag keeps
  in-memory variables (Query has no providers). Remaining provider-less
  surfaces return empty/default state (voice credentials, Facebook
  settings, publication broadcasts). Session game-time/queue listener
  pushes (methods 4/5/6): 5/6 now emit for queued desktop restores
  (see §B); 4 (game-time warning) has no source and stays silent.
  Remaining desktop work is
  behavioral depth, not service coverage.
- `bna.rpc` internal services (18 services, integer service ids /
  `RpcMessage` envelope; management `bna-rpc-internal-services.md`) are
  local UI/core IPC — **out of scope** per the scope rule above.

### E5. Remote tool endpoints (Nydus, API gateway, telemetry; TACT/CDN out)

Local agent HTTP API (127.0.0.1) and `bna.rpc` are out of scope; the remote
services the tools connect to are in scope. Inventory from management
`wow-classic/1.13.2/31650/bgs/connection-targets.md`,
`battle.net/bna/2.50.6/16125/specification/authentication-architecture.md`,
`battle.net/bna/2.50.6/16125/specification/content-delivery-formats.md`, and
`battle.net/agent/2.39.4/9390/`:

| Surface | International hosts | Chinese variant(s) | Tavern status |
| --- | --- | --- | --- |
| In-client login portal | `{region}.actual.battle.net` (`/client/login/external`); `{region}.bgs.battle.net` is internal/staging only — see note | `*.battlenet.com.cn` | account-server `/client/login/external` and Nydus `/WoW/{locale}/client/login/external` |
| Account web | `account.battle.net`, `account.blizzard.com` (`/geoip`, `/login/{locale}/`, `/login/sso`) | `www.battlenet.com.cn`, `account.blzstatic.cn` | account-server web login + `/geoip` (JSON + `X-Geoip-Region`/`X-Geoip-Country`) exist |
| OAuth / token exchange | `oauth.battle.net` (`/token` RFC 8693, `/authorize`) | `oauth.battlenet.com.cn` | oauth-server OIDC + RFC 8693 token-exchange implemented; issuer/endpoints derive from `ISSUER_URL`, CN issuer discovery tested |
| TACT/CDN discovery (Ribbit) | `{region}.patch.battle.net:1119` (`/{product}/versions`, `/{product}/cdns`, `/{product}/bgdl`), `{region}.version.battle.net` (`/v2/products/...`), `tact-metadata.battle.net:80/bnet/metadata` | `cn.version.battlenet.com.cn:1119`, `cn.patch.battlenet.com.cn`, `{region}.version.battlenet.com.cn` | **out of scope** — Ribbit API already in cascette-rs (`cascette-ribbit`) |
| CDN depot files | `{region}.depot.battle.net:1119` (`/{hash}.{usage}`) | `{region}.depot.battlenet.com.cn:1119` | **out of scope** — TACT/CDN content delivery is cascette-rs (`cascette-formats`, `cascette-protocol`) |
| Nydus web API | `nydus.battle.net` (`/geoip`, `/App/{product}/setup/app`, `/WoW/{locale}/client/...`, `/Bnet/zxx/client/bgs-key-fingerprint`, checkout) | `nydus.battlenet.com.cn` | **implemented** (minimal JSON/HTML responses; key-fingerprint bundle from `BGS_KEY_FINGERPRINT_PATH`) |
| Blizzard API | `us.api.blizzard.com/Client/EntitlementService/v1` | — | **implemented** (Bearer JWT + `commerce.entitlements.basic`; ownership from `account_licenses`; response key unproven — see below) |
| Shop / store | `shop.battle.net`, `{region}.shop.battle.net` | `www.battlenet.com.cn` | not implemented (store pages; optional) |
| Telemetry | `telemetry-in.battle.net/data`, `rum.battle.net/collect` | `telemetry-in.battlenet.com.cn`, `rum.battlenet.com.cn` | **implemented** (`POST /data`, `POST /collect` accept and discard with 204) |

`.bgs.battle.net` is an internal/staging-only portal (Blizzard employees):
`os::sockaddr::ResolveBattleNetAddress` (1.13.2.31650 `0x1412fa290`) compares
the portal name against a 13-entry staging allowlist at `0x141cc3610` (`st1`,
`st-us`, `st2`, `st-eu`, `st3`, `st-kr`, `st5`, `st-cn`, `wow-dev`, `st21`-
`st25`); only on a match does the `cmovne` at `0x1412fa68e` pick
`.bgs.battle.net`, otherwise `.actual.battle.net`. Production region values
(`us`/`eu`/`kr`/`tw`/`cn`) never match, so production clients always use
`.actual.battle.net`. The same staging list exists in 1.60.1.71619. Not a
Tavern target.

**Landed 2026-12-26 (E5 stubs):** `tavern-account` now serves the Nydus
paths (`/App/{product}/setup/app`, `/App/{product}/setup/error/{code}`,
`/Bnet/{locale}/client/bgs-key-fingerprint`, `/Bnet/{locale}/client/
checkout{,nav}`, `/WoW/{locale}/client/{login/external,gametime,
product-requirements-complete,transactions,support/gvas,support/
gvas-cannot-start,buy/bfa}`), telemetry `POST /data` and `POST /collect`,
and `POST /Client/EntitlementService/v1/GetOwnedLicenseIds` (Bearer JWT
verified against `ISSUER_URL`; requires `commerce.entitlements.basic`;
returns requested IDs present in `account_licenses` as
`{"ownedLicenseIds":[...]}`). The router is host-agnostic, so the
`.com.cn` variants resolve to the same handlers when DNS points at Tavern;
`geoip` now also emits `X-Geoip-Region`/`X-Geoip-Country` for the
bootstrapper. `oauth-server` derives discovery/issuer/token-exchange
issuer from `ISSUER_URL` (CN issuer discovery test added; token exchange
covered by the existing DB-backed flow). Open questions: Nydus
`setup/app` and page endpoints return minimal `{}`/HTML placeholders
because exact production payloads are not specified; the
`GetOwnedLicenseIds` response field name is unproven (capture required) and
`BGS_KEY_FINGERPRINT_PATH` must point at the signed cert bundle.
Ribbit/TACT/CDN stays in cascette-rs — this plan does not duplicate it.

### E6. Verification

- Extend `dev/verify_bgs_protos.py` with a coverage gate: every client BGS
  service has a constant and a dispatch arm; every client BGS message has a
  Tavern counterpart per generation; report per-service implemented/known
  counts. **Landed 2026-12-26:** verifier reports message coverage
  (`650/650`, missing 0), service dispatch (50/50 implemented, 0
  known-not-implemented), service hashes (50 constants), method ids, and
  message shapes (779 tavern messages, 779 exact, 0 non-exact,
  0 failures).
- Unit tests per handler; synthetic client flows for each new service;
  descriptor-shape tests matching this plan's generation matrix.
  **Status:** 144 tests pass across the workspace (handler flows for every
  service area, BGS frame/descriptor shape tests, endpoint inventory tests).
  **§E7:** the verifier carries a manual binary-only-service table for the
  four service-only proto declarations that descriptors cannot prove
  (ClubService, ClubListener, legacy notification NotificationService and
  NotificationListener).
- Endpoint inventory tests: every host in the E5 table resolves to a
  Tavern handler or is documented as out of scope. **Status:** tests in
  `crates/tavern-account/tests/infra_endpoints.rs` cover Nydus paths, CN
  hosts, telemetry, GeoIP headers, key-fingerprint bundle, and entitlement
  auth/scope/issuer; `crates/tavern-oauth/tests/oauth_flow.rs` covers CN
  issuer discovery.

### E7. REA-verified binary-only services and generation specifics (2026-12-26)

REA 7.1.0 + Ghidra 12.2 analysis of bna 2.50.6 Windows
(`battle.net.dll`, SHA-256
`4f4b3d5349cd398a21785d82928112ee43caf729a36cff43168cccb6a5234700`),
with string/byte corroboration from bna 2.54.2 Windows (`battle.net.dll`,
SHA-256
`7ad883816f6d210ebcd124f5c10183d8c73561960c76a98b237c0f36df8b86fa`)
and the macOS `battle.net-core` 2.50.6 binary, found **four BGS services
that the descriptor trees omit**. Their service-only `.proto` files are
not embedded (the request/notification message files are), but the
generated client registration code and routing keys are present. The
descriptor-derived 46-service inventory is therefore **50 services**;
G6 bna registers **36 services / 251 methods** (169 descriptor methods +
56 + 21 + 4 + 1 code-registered methods), not 32 / 169.

Verified from bna 2.50.6 `BattleNetClubs`/`BattleNetNotification`
registration functions (`FUN_1098eff0`, `FUN_1098e010`, `FUN_10993650`,
`FUN_10321510`) and routing-key immediates in game clients 1.14.0+
(REA Ghidra import of the 45 MB+ game clients times out/OOMs; the
client-side presence/absence below is a bounded byte scan of the named
decrypted binaries, not a full disassembly):

| Service (descriptor_name) | Hash | Methods | Tavern status | Generations observed |
| --- | --- | ---: | --- | --- |
| `bnet.protocol.club.v1.ClubService` | `0xE273DE0E` | 56 | **implemented** — 53/56 bindings (50 Windows + 3 macOS); 3 unproven ignored | G1-G5 routing keys + G6 registered |
| `bnet.protocol.club.v1.ClubListener` | `0x80909D73` | 21 | **implemented** — 19/21 pushes (OnUnsubscribe, OnStreamUnreadIndicator never emitted) | G1-G5 routing keys + G6 registered |
| `bnet.protocol.notification.NotificationService` | `0x0CBE3C43` | 4 | **implemented** — SendNotification relay; 3 unproven ignored | G1-G3 routing key (SendNotification 1) + G6 registered; absent G4-G5 |
| `bnet.protocol.notification.NotificationListener` | `0xE1CB2EA8` | 1 | **implemented** — OnNotificationReceived push | G1-G3 routing key (OnNotificationReceived 1) + G6 registered; absent G4-G5 |

`ClubService`/`ClubListener` routing-key immediates are present in the
decrypted 1.14.0, 1.14.4, 1.15.8, 1.15.9, 1.60.1, 2.5.3, 3.4.3, and
4.4.2 binaries (and in 1.15.0/1.15.9/2.5.6/5.5.4 builds scanned); the
5.5.3 Eidolon dump is partial for this metric. The 1.13.x binaries use
the older `battle.net.aurora` SDK and carry no 32/64-bit service-hash
immediates; whether G0 uses these two services is not established by
this scan. Game clients 1.15.9/1.60.1 (G4/G5) drop the notification v1
service/listener and use notification v2 only; 1.14.0-1.15.8 (G1-G3)
carry notification v1 routing keys in addition to the descriptor-backed
v2 services in G3 (1.15.8 has both). bna 2.50.6 registers both
notification v1 and v2 service/listener pairs (same registration function
`FUN_10321510`) and calls `SendNotificationV1`/`SendNotificationV2`
separately; 2.54.2 carries the same 36 service full names.

#### ClubService methods (56; routing prefix `0x40000000`)

```text
1 Subscribe, 2 Unsubscribe, 3 Create, 4 Destroy, 5 GetDescription,
6 GetClubType, 7 UpdateClubState, 8 UpdateClubSettings,
0x1d AddMember, 0x1e Join, 0x1f Leave, 0x20 Kick, 0x21 GetMember,
0x22 GetMembers, 0x23 UpdateMemberState, 0x24 UpdateSubscriberState,
0x25 AssignRole, 0x26 UnassignRole, 0x32 SendInvitation, 0x33 AcceptInvitation,
0x34 DeclineInvitation, 0x35 RevokeInvitation, 0x36 GetInvitation,
0x37 GetInvitations, 0x3c SendSuggestion, 0x3d AcceptSuggestion,
0x3e DeclineSuggestion, 0x3f GetSuggestion, 0x40 GetSuggestions,
0x46 CreateTicket, 0x47 DestroyTicket, 0x48 RedeemTicket, 0x49 GetTicket,
0x4a GetTickets, 0x50 AddBan, 0x51 RemoveBan, 0x52 GetBan, 0x53 GetBans,
0x64 SubscribeStream, 0x65 UnsubscribeStream, 0x66 CreateStream,
0x67 DestroyStream, 0x68 GetStream, 0x69 GetStreams, 0x6a UpdateStreamState,
0x6b SetStreamFocus, 0x6c GetStreamVoiceToken, 0x6d KickFromStreamVoice,
0x96 CreateMessage, 0x97 DestroyMessage, 0x98 EditMessage,
0x99 SetMessagePinned, 0x9a SetTypingIndicator, 0x9b AdvanceStreamViewTime,
0x9c GetStreamHistory, 0x9d GetStreamMessage
```

#### ClubListener methods (21; routing prefix `0xc0000000`)

```text
1 OnSubscribe, 2 OnUnsubscribe, 3 OnStateChanged, 4 OnSettingsChanged,
0x1e OnMemberAdded, 0x1f OnMemberRemoved, 0x20 OnMemberStateChanged,
0x21 OnSubscriberStateChanged, 0x22 OnMemberRoleChanged,
0x32 OnInvitationAdded, 0x33 OnInvitationRemoved,
0x46 OnSuggestionAdded, 0x47 OnSuggestionRemoved,
0x64 OnStreamAdded, 0x65 OnStreamRemoved, 0x66 OnStreamStateChanged,
0x96 OnStreamMessageAdded, 0x98 OnStreamMessageUpdated,
0x99 OnStreamTypingIndicator, 0x9a OnStreamUnreadIndicator,
0x9b OnStreamAdvanceViewTime
```

#### Notification v1 methods (legacy; 4 + 1)

```text
NotificationService (0x0CBE3C43): 1 SendNotification, 6 Subscribe,
7 Unsubscribe, 8 Publish. Registered with plain method ids (no 0x40000000
flag in the registration table); bna calls SendNotification with the v1
Notification message.
NotificationListener (0xE1CB2EA8): 1 OnNotificationReceived
(routing key 0x80000001, not the 0xc0000000 direct-listener prefix).
```

#### Verified bna client behavior (2.50.6)

- **Auth / A2 / A3:** `BattleNetAuthentication::RegisterServices`
  (`FUN_10994f40`) registers AuthenticationListener methods 1-4
  unconditionally (OnLogonComplete, OnLogonQueueUpdate, OnLogonQueueEnd,
  OnExternalChallenge); `LogonRequestV2` has no queue opt-in field, so the
  desktop client expects queued logon pushes without an opt-in bit.
  AuthenticationService Logon/VerifyAuthToken/GenerateAuthToken are all
  instantiated (`SendOnBnetThread`). The desktop binary reads config
  `web_auth_url`, extracts query parameter `externalChallenge`, and only
  treats values equal to `login` as the web-auth entry (`FUN_10466c50`);
  it logs `External Challenge URL: `. `AcceptExternalChallenge(
  challenge_payload, AuthToken)` is the callback; token format remains an
  opaque bytes question (no format parser in bna).
- **A2 string evidence:** `/client/login/external?targetRegion=` appears
  in 1.13.2, 1.14.0, 1.14.4, and 1.60.1, but not in the decrypted
  1.15.8/1.15.9 binaries (which retain the account login/sso URLs and
  `ExternalChallengeNotification` handling). The exact 1.15.x challenge
  URL remains open.
- **Session / B:** SessionService registers all six methods (1-6).
  **Corrected 2026-12-28** (Windows `battle.net.dll` REA): the earlier
  "no send path" claim was wrong — `FUN_109953a0`, called from
  `BattleNetSessions::RegisterServices` (`FUN_1033ff60`) before the
  listener table, builds outbound method descriptors for **all six**
  methods on `0x7b37d770`: CreateSession `0x40000001`, RestoreSession
  `0x40000002` (name bytes `0x5365726f74736552` + `0x6e6f` =
  "RestoreSession"), DestroySession `0x40000003`, GetSignedSessionState
  `0x40000004`, GetSessionState `0x40000005`, MarkSessionAlive
  `0x40000006`. `ERROR_SESSION_KEY_EXPIRED` also exists in the client
  error-name enum. Empirical corroboration: the desktop app survives
  restarts with a live session, which requires a working restore path.
  SessionListener registers methods 1, 2, 5, 6 (OnSessionCreated,
  OnSessionDestroyed, OnSessionQueueUpdated, OnSessionQueueEnd); method 4
  (OnSessionGameTimeWarning) is not registered by bna 2.50.6. The
  CreateSession callback arms its timer from
  `SessionVariables.creation_timeout_s * 1000` and logs
  `CreateSession timed out` / `CreateSession failure`. `BattleNetLogin::
  GetIGRInfo` calls GetSessionState and checks presence of
  `session`, `billing.benefactor`, and a benefactor boolean; it logs
  `missing data in GetSessionState response` (with hasSession/hasBilling/
  hasBenefactor) or `non-zero GetSessionState response` when absent.
  **Windows 2.50.6 REA (2026-12-28, `battle.net.dll` SHA-256
  `4f4b3d53…`):** `FUN_10995a20` builds the SessionListener dispatch
  table — OnSessionCreated (1/`0xc0000001`), OnSessionDestroyed (2),
  OnSessionGameTimeWarning (4), OnSessionQueueUpdated (5/`0xc0000005`),
  OnSessionQueueEnd (6/`0xc0000006`) — and `FUN_1033ff60`
  (`BattleNetSessions::RegisterServices`) registers
  `ListenOnBnetThread` lambdas for `SessionQueueUpdatedNotification`,
  `SessionQueueEndNotification`, `SessionCreatedNotification`, and
  `SessionDestroyedNotification` (e.g. `FUN_10950620` builds
  `InboundUnidirectionalWithClientIdParser<SessionQueueEndNotification>`
  for `0xbca72135`/6/`0xc0000006`). The desktop **session** queue is
  therefore separate from the logon queue on `AuthenticationListener`:
  a queued desktop session request is notified via SessionListener
  methods 5/6, and completion rides the RPC response plus
  `OnSessionCreated`. The binary also carries `RestoreSessionRequest`/
  `RestoreSessionResponse` RTTI and the `RestoreSession` method string;
  `sso_id`/`sso_secret` are v1 `LogonResult` realm-join credentials
  (fields 11/12), not restore inputs — the restore credential is
  `session_key` (`RestoreSessionRequest` field 2).
- **Method usage (bna outbound `SendOnBnetThread` / inbound
  `ListenOnBnetThread` RTTI):**
  - ChannelService calls 8 of 23 methods: AcceptInvitation,
    DeclineInvitation, FindChannel, GetJoinVoiceToken, Leave, SendInvitation,
    SetMemberAttribute, Subscribe; ChannelMembershipService calls Subscribe.
    ChannelListener subscribes to 6 of 11 notifications (AttributeChanged,
    InvitationRemoved, MemberAdded, MemberAttributeChanged, MemberRemoved,
    SendMessage); ChannelMembershipListener subscribes to 4 of 4.
  - ClubMembershipService calls Subscribe, Unsubscribe,
    UpdateClubSharedSettings, GetStreamMentions, RemoveStreamMentions,
    AdvanceStreamMentionViewTime (no GetState call observed); listener
    subscribes to all 8. ClubService calls 50 of 56 methods (not observed:
    AddMember 0x1d, GetMember 0x21, GetInvitation 0x36, GetSuggestion
    0x3f, GetStream 0x68, SetMessagePinned 0x99); ClubListener subscribers
    consume all 21 notifications.
  - FriendsService calls 11 of 14 (not observed: IsFriend, Unsubscribe,
    RevokeAllInvitations); listener subscribes to all 7. PresenceService
    uses all 4 methods and both listener notifications.
  - WhisperService uses 6 of 7 methods (Subscribe, SendWhisper,
    GetWhisperHistory, AdvanceViewTime, AdvanceClearTime, SetTypingIndicator;
    not observed: Unsubscribe); WhisperListener subscribes to all 6
    notifications including WhisperEchoNotification. BlockList calls
    Subscribe, BlockPlayer, UnblockPlayer; listener subscribes both
    notifications.
  - Notification v2 sends SendNotification (1) and listens
    NotificationReceived (1); v1 legacy uses SendNotification (1) /
    OnNotificationReceived (1) as above. Report v3 sends SubmitReport;
    Resources uses GetContentHandle only (no GetTitleIcons call); Voice
    uses both methods; SocialNetwork uses only
    GetFacebookAccountLinkStatus and GetFacebookBnetFriends (no AuthCode
    or Settings call); RecentPlayers calls Subscribe only; Diag listens
    SetVarRequest only (no GetVar/SetVar/Query calls); Publication listens
    PublicationReceivedNotification; Account v1 calls GetAccountState,
    GetGameAccountState, GetGameTimeRemainingInfo, GetAuthorizedData, and
    SubscriptionUpdate (Subscribe/Unsubscribe).

#### Binding audit (2026-12-26, REA evidence)

- **ClubService (53/56 outbound methods proven):** bna 2.50.6 Windows
  `SendOnBnetThread` RTTI provides request -> response pairs for 50
  methods; macOS bna 2.50.6 `battle.net-core` (SHA-256
  `66efaa155cce6757f7a7262db12b962fe5358655443023c9a5ed59394a53fecf`,
  REA file-string windows at offsets 34999555, 35041116, 35084383) adds
  `GetMemberRequest -> GetMemberResponse`,
  `GetSuggestionRequest -> GetSuggestionResponse`, and
  `GetStreamRequest -> GetStreamResponse`. Non-NoData responses verified:
  `CreateRequest -> CreateResponse`,
  `CreateMessageRequest -> CreateMessageResponse`,
  `CreateStreamRequest -> CreateStreamResponse`,
  `CreateTicketRequest -> CreateTicketResponse`,
  `DestroyMessageRequest -> DestroyMessageResponse`,
  `EditMessageRequest -> EditMessageResponse`,
  `GetBanRequest -> GetBanResponse`, `GetBansRequest -> GetBansResponse`,
  `GetClubTypeRequest -> GetClubTypeResponse`,
  `GetDescriptionRequest -> GetDescriptionResponse`,
  `GetInvitationsRequest -> GetInvitationsResponse`,
  `GetMembersRequest -> GetMembersResponse`,
  `GetStreamHistoryRequest -> GetStreamHistoryResponse`,
  `GetStreamMessageRequest -> GetStreamMessageResponse`,
  `GetStreamVoiceTokenRequest -> GetStreamVoiceTokenResponse`,
  `GetStreamsRequest -> GetStreamsResponse`,
  `GetSuggestionsRequest -> GetSuggestionsResponse`,
  `GetTicketRequest -> GetTicketResponse`,
  `GetTicketsRequest -> GetTicketsResponse`; the remaining observed
  methods take the matching `*Request` and use RPCStatus-only (NoData)
  replies. **Unproven bindings stay unimplemented:** AddMember (0x1d),
  GetInvitation (0x36), and SetMessagePinned (0x99). Negative evidence
  (2026-12-26): bna 2.50.6 Windows/macOS, bna 2.51.0.17296, and bna
  2.54.2.18141 contain only request message RTTI/registration names for
  these three bindings; no `SendOnBnetThread` instantiation, call site, or
  routing key exists. macOS 2.50.6 has prototype RTTI for
  `GetInvitationResponse` only (message metadata, no call binding).
- **ClubListener (21/21 proven):** all 21 `*Notification` message types
  from `club_notification.proto` are subscribed by bna
  `ListenOnBnetThread` and map to the listener method ids in `method_id`.
- **Legacy notification v1:** `SendNotification` (1) takes the v1
  `Notification` message and has an RPCStatus-only (NoData) reply;
  `OnNotificationReceived` (1) pushes the v1 `Notification` message.
  Added the collision shapes `NotificationV1` and `TargetV1` (exact
  matches to the bna 2.50.6 `notification_types.proto` descriptor) and
  corrected `Subscription.target` to `TargetV1`. Subscribe (6),
  Unsubscribe (7), and Publish (8) bindings remain unproven and are
  intentionally not implemented. Negative evidence (2026-12-26): the bna
  2.50.6 method registration table names ids 1, 6, 7, 8, but no tool binary
  carries request wrapper classes (`SubscribeRequest`, `UnsubscribeRequest`,
  `PublishRequest`) or routing keys for ids 6-8; game clients 1.13.2
  through 1.60.1 likewise have no legacy notification v1 routing keys for
  those ids on the BGS connection (1.13.2 has a world-connection key only
  for method 1 under the G0 package-qualified naming documented below).

#### REA gate for implementation

Every §E7 code change — and every remaining E3/E4 behavioral-depth change —
must verify the specific service against the client/tool generation it
targets before implementation:

1. **Name the evidence target.** Record the exact build/tool binary and its
   SHA-256 (representative descriptor tree per generation, plus bna 2.50.6
   and, where relevant, bna 2.54.2/macOS 2.50.6).
2. **Prove the wire contract.** Verify service hash, method ID, request
   message, response message, field numbers/labels/oneofs, and whether the
   client actually instantiates the send path or listener. Use embedded
   descriptors plus REA strings/RTTI/registration code/call sites; do not
   infer request/response pairings from method names, message names,
   management prose, or another generation.
3. **Do not invent unproven fields.** If a method binding, response field,
   or reply semantic cannot be proved in a client/tool binary, leave it
   unimplemented/unset and record the open question here; do not fabricate
   fields, replies, or behavior.
4. **Pin the result.** Add descriptor-shape/method/hash/handler tests that
   match the verified shapes and update `docs/bgs-service-map.md` with the
   generation result.
5. **Closure rule.** Mark a work item landed only when the REA check, code,
   tests, and docs are complete. Capture-only details stay open until
   captured; a bounded scan or timeout is recorded as unverified, never as
   absence.

Work:

- **Four service constants and method-id tables (REA-gated) — landed
  2026-12-26:** added the four service hashes + FNV tests (`CLUB_SERVICE_V1`
  `0xE273DE0E`, `CLUB_LISTENER_V1` `0x80909D73`,
  `NOTIFICATION_SERVICE_V1_LEGACY` `0x0CBE3C43`,
  `NOTIFICATION_LISTENER_V1_LEGACY` `0xE1CB2EA8`), method-id modules
  (ClubService 56, ClubListener 21, legacy NotificationService 4, legacy
  NotificationListener 1), dispatch arms (known-not-implemented logs), and
  the verifier's manual binary-only-service table + dispatch check. Method
  request/response bindings are **not** yet audited for every method; legacy
  notification v1 Subscribe/Unsubscribe/Publish payload/reply types remain
  unverified and those arms must not be implemented until proven.
- **ClubService/ClubListener — landed 2026-12-26 (proven surface only):**
  implemented the 50 Windows-proven plus 3 macOS-proven ClubService
  bindings (53/56) with an in-memory club backend (clubs/streams/messages/
  members/roles/states/invitations/suggestions/tickets/bans/settings) and
  19/21 ClubListener pushes (OnUnsubscribe and OnStreamUnreadIndicator are
  defined but never emitted — no unsubscribe fanout and no
  unread-indicator state); the three unproven bindings (AddMember,
  GetInvitation, SetMessagePinned) remain unimplemented and logged. Added
  37 V-suffixed club.v1.client collision aliases from the 1.60.1.71619
  descriptors (plus corrected four nested type references) so the handler
  wire shapes match the client package; 779 tavern messages now match
  exactly (0 deltas). Server semantics without client evidence remain open
  and documented.
- **Legacy notification v1 — partially landed 2026-12-26:** implemented
  `SendNotification` and `OnNotificationReceived` with the proven v1
  `NotificationV1`/`TargetV1` shapes and `0xE1CB2EA8`/`0x80000001`
  routing; relay targets `target_account_id.low` to the active session and
  replies NoData. Subscribe/Unsubscribe/Publish remain unimplemented until
  their payload/reply types are proven via REA. Keep v2 notification
  behavior intact; dispatch by service hash, not guessed dialect.
- **Per-generation shape audit — landed 2026-12-26:** resolved all 12
  previously known message deltas against the per-build descriptor
  shapes (now **779/779 exact, 0 non-exact**): `ObjectAddress.object_id`
  to uint64, client `ErrorInfo` (object_address/status/service_hash/
  method_id), `LogonOptions` oneof `additional_id` (email/phone_number),
  required `LogonQueueUpdateRequest` fields, `PrivacyInfo` enum
  `GameInfoPrivacy`, `AccountState.government_curfew` (1.14+), optional
  tags on `GetAccountStateResponse`/`GetGameAccountStateResponse`,
  `GameTimeRemainingInfo.seconds_remaining_until_kick`,
  `GameSessionInfo.start_time`, `IgrId.game_account` oneof variant, and
  the G5 superset `AccountLevelInfo` fields (identity_check_status,
  ratings_board_minimum_age, phone_number, birthdate,
  legal_country_feature_restrictions_applied, opt_ins, age_verification;
  enum `IdentityVerificationStatus`). New collision shapes
  `NotificationV1`/`TargetV1` and the 37 club.v1.client aliases are exact
  matches in the named builds.
- **G0 and client-side usage — resolved 2026-12-26 (bounded REA/disassembly
  of 1.13.2.31650 `Wow.dump.exe`, no full Ghidra import needed):** the
  1.13.2 client does carry ClubService/ClubListener, notification v1, and
  other social service wrappers (`wowbattlenet::auroraclubs`,
  `aurorafriendscache`, `aurorapresencecache`, `auroranotifications`).
  Their service hashes are FNV-1a of the **package-qualified** 1.13.2
  names (`bgs.protocol.*`), not the `bnet.protocol.*` `descriptor_name`
  hashes from the descriptors: ClubService `0xCBEDD5C7`, ClubListener
  `0x40BE3344`, NotificationService `0x53C8C253`, NotificationListener
  `0xC1490E58`, FriendsService `0xABDFED63`, FriendsListener `0xA6717548`,
  PresenceService `0xD8F94B3B`, PresenceListener `0xE8836F50`,
  UserManagerService `0x8EE5694E`, UserManagerListener `0xB3426BB3`,
  ClubMembershipService `0xC1A60DF9`, ClubMembershipListener `0x0615039E`,
  ReportService v1 `0x724F5F47`, ReportService v2 `0xA2480772`,
  ResourcesService `0x4B104C53`.
  However, these RPCs go over the **world/game connection** as opcode
  `0x36f4` with framing `u16 0x36f4, u64 key64 (hash << 32 | method key),
  u64 0, u32 token, u32 payload_size, protobuf payload`
  (`auroradispatcher` transport callback `0x1412b5ad0` -> `SendGamePacket`
  `0x14082dc70` on world manager `DAT_14261e7c0`). They are **not** sent on
  the BGS logon connection handled by Tavern, which uses the
  descriptor_name-hashed core services only (`bgs::` stubs). Tavern stops
  at the realm-join handoff (§Out of scope), so no G0 social-service aliases
  or push hashes are added; the G0 hashes are pinned in a `service_hash.rs`
  test only. `docs/bgs-service-map.md` documents total 50 services, G6 36
  services / 251 methods, the descriptor blind spot, and G1-G3 legacy
  notification v1 presence vs G4-G5 absence.
- Re-run the verifier and add descriptor-shape tests for the binary-only
  services' method tables; keep REA evidence identifiers/offsets with the
  landed rows.

## Out of scope

- Local-only tool services: `bna.rpc` UI/core IPC and the Agent loopback HTTP
  API (127.0.0.1). Network services on `battle.net` / `blizzard.com` and
  their Chinese domain variants are in scope (§E).
- Ribbit API / TACT/CDN content delivery — implemented in cascette-rs
  (`cascette-ribbit` and the NGDP/BLTE/CASC crates).
- Internal/staging Battle.net portals (`*.bgs.battle.net`, staging names
  `st*`/`wow-dev`) — Blizzard employee infrastructure, not targeted.
- The world/game server (tavern stops at the realm-join handoff).
- Retail 2.4.3/3.3.5a 256-bit realm SRP6.
- Real per-account authenticator MFA (the current code accepts any non-empty
  code as a placeholder).
