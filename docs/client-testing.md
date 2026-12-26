# Client Testing (WoW Classic 1.13.x against Tavern)

This document is the full process for running a real WoW Classic 1.13.x
client against a fully local Tavern stack: account/login HTTPS, BGS v1
transport, and the pre-realm-join handoff. It covers the setup as currently
understood; the parts that are not yet verified against a real client are
marked **pending** and listed in [Open Questions](#6-open-questions).

The synthetic test flow (no real client) lives in
[`docs/testing.md`](testing.md) and is the regression baseline for this doc.

## 1. Scope

- **Target builds**: the 1.13.x client line, focused on `1.13.2.31650`
  (first live Classic build). The 1.14.x-1.15.8 line shares the same BGS v1,
  TACT, and CDN connection targets, so most of this doc applies there too.
  The v2 game-client dialect (1.15.9+, 1.60.1.x, 2.5.6+, 5.5.4+) uses the same
  TCP/TLS 1119 listener and banner but different RPCs and auth flow; its
  capture procedure is in `management/src/reverse-engineering/wow-classic/
  v2-capture-run.md` and its implementation work in [`PLAN.md`](../PLAN.md).
- **Live installs**: the 1.13.2 harness is built from
  `~/Downloads/battle.net/wow_classic/1.13.2.31650.windows-win64` (§4.2);
  the harness prefix itself is not currently present and is rebuilt per §4.
  The four modern (v2-dialect) installs live in a separate wine prefix —
  inventory and run plan in §9.
- **In scope**: client login (in-client HTTPS+JSON), BGS v1 logon, realm
  list, and the realm-join handoff (`Command_RealmJoinRequest_v1` →
  `Param_ServerAddresses` + `Param_JoinSecret` + `Param_RealmJoinTicket` +
  `Param_BnetSessionKey`).
- **Out of scope**: the world/game server (tavern stops at the join
  handoff), the Battle.net desktop app, and the 1.14.x web-SRP login path.

## 2. Architecture

The 1.13.2 client contacts five endpoints during a login. All are served
locally:

| Endpoint (as dialed by the client) | Port | Protocol | Served by | Purpose |
|---|---|---|---|---|
| `us.wowemu.dev` | 443 | HTTPS | account-server | `POST /client/login/external` |
| `us.wowemu.dev` | 1119 | TLS (raw TCP) | bgs-server | BGS v1/v2 game client (banner + Aurora RPC) |
| `localhost` | 8000 | HTTP | range_http_server (mirror) | `GET /bnet/bundle` (cert bundle) |
| `localhost` | 8000 | HTTP | range_http_server (mirror) | CDN data (`tpr/wow/...`) |
| `localhost` | 8119 | WS | bgs-server | BGS v2 desktop app (not used by 1.13.x) |

The client's hostnames are redirected by the wow-patcher (`.actual.battle.net`
→ `.wowemu.dev`) and `/etc/hosts`. The CDN needs no patched hostnames: the
archived builds carry a `.build.info` that already points `CDN Hosts` /
`CDN Servers` at `localhost:8000`, so the client initializes CASC from the
local file and never queries the patch service.

### Login chain (1.13.2, per the RE corpus)

1. Client POSTs `https://us.wowemu.dev/client/login/external?targetRegion=us`
   with `{"inputs":[{account_name},{password}],"program_id":"WoW",...}` —
   plaintext over TLS, no SRP.
2. Server replies `authentication_state` in `LOGIN_FORM` → `LEGAL` (ToS) →
   `DONE`, carrying a `login_ticket` plus `auth.permit` cookies.
3. Client opens TLS on 1119, does the banner exchange (`"WORLD OF WARCRAFT
   CONNECTION - SERVER TO CLIENT - V2"`), then `ConnectionService.Connect`,
   a lean `Logon` (no credentials), and
   `AuthenticationService.VerifyWebCredentials` with the `login_ticket`.
4. Server pushes `OnLogonComplete` (`LogonResult` with `session_key`).
5. Client reads account state (`GetAccountState` 30 / `GetGameAccountState`
   31) and runs the realm flow via `GameUtilities.ProcessClientRequest`:
   realm-list ticket → realm list → realm join handoff.

## 3. Server-side setup

### 3.1 Database

Tavern needs Postgres 16; the `dev/db.sh` wrapper runs it in podman.

```bash
cd /path/to/tavern
bash dev/db.sh up                    # first run: creates tavern-db on 127.0.0.1:5432
DATABASE_URL=postgres://tavern:tavern@localhost:5432/tavern \
  cargo sqlx migrate run --source crates/tavern-db/migrations   # 26 migrations
podman exec -i tavern-db psql -U tavern -d tavern < docs/test-accounts.sql
```

`docs/test-accounts.sql` seeds the reference accounts (1001-1010); account
`1001` (`test@example.com` / `password`) is the one used below.

### 3.2 TLS material

Two key pairs are involved (see wow-patcher
`docs/src/custom-cert-bundle.md`):

- **Bundle-signing key**: `wow-patcher/data/tls/bundle-signing-key.pem`.
  Its modulus is injected into the client binary
  (`--rsa-file data/tls/bundle-signing-modulus.bin`) and the client verifies
  the served bundle's signature against it.
- **TLS CA + leaf**: the leaf is what tavern presents on 443/1119. It must
  be signed by the CA whose SPKI hash is listed in the bundle
  (`RootCAPublicKeys`), or the client's bundle-based chain validation
  rejects it.

The client's CN comparator matches the certificate CN against the *dialed
host* (exact, or `*.`-wildcard suffix). The wow-patcher stock leaf
(`CN=*.actual.wowemu.dev`) does **not** match `us.wowemu.dev`, so a
matching leaf is required:

```bash
# tavern/dev/tls/leaf-wowemu.pem + leaf-wowemu.key, generated 2026-08-16:
# CN=*.wowemu.dev, SANs cover wowemu.dev/*.wowemu.dev/127.0.0.1, signed by
# the existing wow-patcher CA (data/tls/ca.pem). The bundle is unchanged.
openssl verify -CAfile <wow-patcher>/data/tls/ca.pem tavern/dev/tls/leaf-wowemu.pem
```

If the client is instead pointed at `127.0.0.1` (`SET portal "127.0.0.1"`
in `Config.wtf`), generate a leaf with `CN=127.0.0.1` — see
[Open Questions](#6-open-questions).

### 3.3 account-server (HTTPS login, port 443)

The account-server serves HTTPS natively when `TLS_CERT_PATH` /
`TLS_KEY_PATH` are set (tavern-core `Config`); otherwise plain HTTP.

Binding 443 as a non-root user needs one sysctl (until reboot):

```bash
sudo sysctl -w net.ipv4.ip_unprivileged_port_start=443
```

```bash
cd /path/to/tavern
T=dev/tls
INSECURE_COOKIES=1 \
DATABASE_URL=postgres://tavern:tavern@localhost:5432/tavern \
ACCOUNT_BASE_URL=https://us.wowemu.dev \
BIND_ADDR=127.0.0.1:443 \
TLS_CERT_PATH=$T/leaf-wowemu.pem TLS_KEY_PATH=$T/leaf-wowemu.key \
nohup ./target/debug/account-server > ~/wow-client-test/account-server.log 2>&1 < /dev/null & disown
```

`ACCOUNT_BASE_URL` must be the URL the client can reach; it is used for
`next_url` in the LEGAL/AUTHENTICATOR states.

Verify: `curl -sk --resolve us.wowemu.dev:443:127.0.0.1
https://us.wowemu.dev/api/location/country-list` returns 244 countries.

### 3.4 bgs-server (BGS v1/v2 game clients, port 1119)

The TCP listener (game-client transport) serves TLS when `BGS_TLS_CERT` /
`BGS_TLS_KEY` are set, and stays plaintext when unset (so the synthetic
test clients keep working). The WebSocket listener on port 8119 serves the
v2 desktop app.

```bash
DATABASE_URL=postgres://tavern:tavern@localhost:5432/tavern \
BGS_TLS_CERT=$T/leaf-wowemu.pem BGS_TLS_KEY=$T/leaf-wowemu.key \
nohup ./target/debug/bgs-server > ~/wow-client-test/bgs-server.log 2>&1 < /dev/null & disown
```

`TCP_BIND_ADDR` (default `127.0.0.1:1119`) relocates the game-client
listener; `REALM_ADDRESS` / `REALM_PORT` (default `127.0.0.1:8085`) set the
world address returned in the join handoff. The advertised realm ID is the
internal `REALM_ID` constant (`0x0101_0100`), not the `REALM_ADDRESS` env
var.

Verify: `echo | openssl s_client -connect 127.0.0.1:1119 -servername
us.wowemu.dev` completes a handshake presenting `CN=*.wowemu.dev`.

### 3.5 Cert bundle serving

The client fetches the signed bundle from the URL injected by the patcher.
Serve the wow-patcher bundle (`data/cert-bundle/bgs-key-fingerprint`) from
the CDN mirror so the range HTTP server on :8000 already serves it:

```bash
cp <wow-patcher>/data/cert-bundle/bgs-key-fingerprint \
  /run/media/$USER/NGDP/mirrors/cdn.blizzard.com/bnet/bundle
curl -s http://localhost:8000/bnet/bundle -o /dev/null -w '%{http_code}\n'  # 200
```

The bundle is 2657 bytes: JSON + `NGIS` magic + 256-byte RSA signature over
`SHA-256(payload || "Blizzard Certificate Bundle")`. It is signed by the
wowemu bundle-signing key, so the client must be patched with
`--rsa-file data/tls/bundle-signing-modulus.bin` (not the default
TrinityCore modulus — see [Open Questions](#6-open-questions)).

### 3.6 hosts / DNS

```text
127.0.0.1 us.wowemu.dev
127.0.0.1 eu.wowemu.dev kr.wowemu.dev tw.wowemu.dev cn.wowemu.dev
127.0.0.1 us.logon.battle.net   # belt and braces; see Open Questions
```

### 3.7 oauth-server

Not needed for the 1.13.x in-client login. It serves the v2 desktop app
(v2 auth + SessionService + OAuth) and the browser web login; the 1.13.2
client posts the login directly to the account-server.

## 4. Client-side prep (WINE)

The client runs under Wine on Linux; the full harness is documented in
cascette-py `docs/installation-verification.md` §4 (fresh prefix on real
disk, CJK fonts, Windows build keys).

### 4.1 WINEPREFIX

```bash
export WINEPREFIX=~/.cache/wow-classic-prefix   # real disk, not /tmp
rm -rf "$WINEPREFIX"
WINEARCH=win64 wineboot --init
winetricks -q cjkfonts
wine reg add "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion" \
  /v CurrentBuild /t REG_SZ /d 19041 /f
wine reg add "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion" \
  /v CurrentBuildNumber /t REG_SZ /d 19041 /f

# The CASC store must start EMPTY. A copied Battle.net store is rejected as
# damaged (CASCRepair.mrk + repair dialog). The client rebuilds the store
# itself from the localhost:8000 mirror on first launch.
rm -rf "$WINEPREFIX/drive_c/wow/Data/data"
mkdir -p "$WINEPREFIX/drive_c/wow/Data/data"
```

### 4.2 Install + patch

```bash
mkdir -p "$WINEPREFIX/drive_c/wow"
cp -a ~/Downloads/battle.net/wow_classic/1.13.2.31650.windows-win64/. \
  "$WINEPREFIX/drive_c/wow/"
cd "$WINEPREFIX/drive_c/wow/_classic_"
wow-patcher -l Wow.exe -o Wow-patched.exe \
  --rsa-file <wow-patcher>/data/tls/bundle-signing-modulus.bin \
  --bgs-portal-domain wowemu.dev \
  --cert-bundle-url http://localhost:8000/bnet/bundle \
  --version-url http://localhost:8000/tpr/wow/versions \
  --cdns-url http://localhost:8000/tpr/wow/cdns
mv Wow-patched.exe Wow.exe
```

The `--cert-bundle-url` value must fit the 59-byte slot in the binary;
`http://localhost:8000/bnet/bundle` does.

### 4.3 TLS trust (empirical, two candidate paths)

The client validates TLS chains against the signed bundle, whose signature
it verifies with the injected modulus. How the pieces land on a real run is
still open (see [Open Questions](#6-open-questions)):

- **Bundle path**: patch `SignatureModulus` so the client accepts the
  served bundle. wow-patcher's notes claim the static `SignatureModulus`
  patch crashes 1.13.2 at startup and that the `launch` (runtime
  WriteProcessMemory) subcommand is required; the management RE docs say
  Arctium replaces it for 1.13.2. This must be resolved on the first live
  run.
- **OS store path**: install `ca.pem` into the Wine prefix's Root cert
  store. If the client's pinning is bypassed for loopback/`127.0.0.1`
  (the RE corpus lists `127.0.0.1` among pinning-bypass hosts), chain
  validation falls through to the OS store and the bundle never matters.
  This path pairs with `SET portal "127.0.0.1"` in
  `WTF/Config.wtf` and a `CN=127.0.0.1` leaf.

### 4.4 Traffic capture (capture-first)

The first live run is a capture run: its goal is a complete record of what
the client dials, not a successful login. Even a failed login is a successful
run if the capture is complete. No troubleshooting or fixes during the run;
analysis happens afterwards, with all three capture sources correlated.

All capture artifacts live in `~/wow-client-test/` — never `/tmp`.

Start tcpdump FIRST, before anything else, on loopback for every tavern port.
It is ground truth: it covers TLS :443 payloads, the raw BGS :1119 session,
and traffic that ignores proxy env vars entirely:

```bash
mkdir -p ~/wow-client-test
sudo tcpdump -i lo -s 0 -w ~/wow-client-test/wow-run.pcap \
  'port 443 or port 1119 or port 8000 or port 8085'
```

Then mitmproxy as a forward proxy, the readable index over plain HTTP
(CDN, bundle). TLS on :443 passes through unmodified — interception would
present mitmproxy's own CA and fail the client's bundle-based trust check;
HTTPS shows as CONNECT flows with the SNI host:port:

```bash
mitmdump --listen-port 8080 --ignore-hosts '.*:443' \
  --save-stream-file ~/wow-client-test/wow-flows.mitm \
  > ~/wow-client-test/mitmdump.log 2>&1 &

export HTTP_PROXY=http://127.0.0.1:8080
export HTTPS_PROXY=http://127.0.0.1:8080
export NO_PROXY=localhost,127.0.0.1
```

`NO_PROXY` keeps the `:8000` mirror/bundle traffic direct — the range HTTP
server logs it with User-Agent and Range headers (third capture source).

Smoke-test both captures before launching the client: fetch through the
proxy and confirm the flow appears in `wow-flows.mitm`; let tcpdump run
during the fetch and confirm packets land in the pcap.

Run the client TWICE:

1. **Ambient run** — launch, sit at the login screen ~2 minutes, submit
   nothing. Records every host the client dials on its own (nydus,
   telemetry, patch/version checks).
2. **Login run** — restart the captures with a new pcap suffix
   (`wow-run-login.pcap`), then submit credentials. Records the login chain.

Once the baseline works, full TLS decryption of the login flow is possible
by adding the mitmproxy CA to the client's trusted store (bundle or Wine
store) and dropping the `--ignore-hosts` filter — do that only after the
plain run is understood.

### 4.5 Launch

```bash
nohup timeout 600 wine "$WINEPREFIX/drive_c/wow/_classic_/Wow.exe" \
  > ~/wow-client-test/wow_run.log 2>&1 &
```

The range HTTP server must be running on :8000 (it serves both the bundle
and the CDN data):

```bash
python3 <cascette-py>/tools/range_http_server.py \
  /run/media/$USER/NGDP/mirrors/cdn.blizzard.com 8000
```

## 5. Verification

### 5.1 Synthetic flow (verified 2026-08-16)

The server-side login chain is verified end-to-end with the real wire
shapes over TLS, using the load-test client:

```bash
# 1. HTTPS login (exact client POST), account 1001
JAR=~/wow-client-test/wow-jar.txt; rm -f $JAR
R1=$(curl -sk --resolve us.wowemu.dev:443:127.0.0.1 -c $JAR \
  -X POST "https://us.wowemu.dev/client/login/external?targetRegion=us" \
  -H "Content-Type: application/json;charset=utf-8" \
  -d '{"inputs":[{"input_id":"account_name","value":"test@example.com"},{"input_id":"password","value":"password"}],"program_id":"WoW","platform_id":"Wn64"}')
# state: LEGAL on first login (ToS), then:
R2=$(curl -sk --resolve us.wowemu.dev:443:127.0.0.1 -b $JAR \
  -X POST "https://us.wowemu.dev/client/login/tos/accept" \
  -H "Content-Type: application/json;charset=utf-8" \
  -d '{"inputs":[{"input_id":"accept_beula","value":"true"},{"input_id":"accept_chat","value":"true"}]}')
T=$(echo "$R2" | python3 -c "import sys,json; print(json.load(sys.stdin)['login_ticket'])")

# 2. BGS flow with the HTTPS-minted ticket
uv run --directory load-test python bgs-client.py --flow character --ticket "$T"
# Expect: Connect → Logon → VWC ok → OnLogonComplete → AccountState →
# SSOT → RealmListTicket → RealmList → LastCharPlayed → CharacterList →
# RealmJoin: ok (127.0.0.1:8085)
```

Once ToS is accepted the login is single-step `DONE`; the ticket is then
consumed by `VerifyWebCredentials` (single-use, mint a fresh one per run).

### 5.2 Real client run — VERIFIED 2026-09-10

The first real run succeeded end to end through the in-scope chain
(1.13.2.31650 under Wine, capture-first workflow):

1. `_classic_/Logs/Client.log` reaches `Client Initialize.` — but only
   after `Data/data` starts EMPTY. A copied Battle.net store (even a
   format-correct one) is rejected: the client writes `CASCRepair.mrk`,
   shows a repair dialog, and exits. With `Data/data` empty the client
   rebuilds the store itself over range requests (HTTP 206) against the
   `localhost:8000` mirror.
2. On login submit, account-server logs the `POST /client/login/external`,
   `ToS (LEGAL) challenge`, `ToS accepted`, `client-login succeeded`.
3. bgs-server logs the TLS TCP accept on 1119, `ConnectResponse`, the lean
   `Logon` (WoW/Win/enUS, build 31650), `VerifyWebCredentials` with the
   HTTPS-minted ticket, `OnLogonComplete`, `GetAccountState` (30),
   `GetGameAccountState` (31), SSOT. The client then reconnects and the
   session is restored from the SSO token.
4. Realm flow: `Command_RealmListTicketRequest_v1` →
   `Command_RealmListRequest_v1` → `Command_LastCharPlayedRequest_v1` →
   `Command_CharacterListRequest_v1` → `Command_RealmJoinRequest_v1`, all
   answered. The client then dials the world address and shows
   `BLZ51901016` — expected: nothing listens there and the world server
   is out of scope. NOTE the join handoff returns the hardcoded realm ID
   `REALM_ID: u32 = 0x0101_0100` from `bin/bgs-server/src/game_utilities.rs`;
   the `REALM_ADDRESS` env var is the world host, not the realm ID.

Open questions settled by this run:

- **BGS TLS framing** works as implemented (TLS first, then banner).
- **Bundle trust path**: the static `SignatureModulus` patch plus the
  served bundle worked on 1.13.2 — no startup crash, no `BLZ51901015`.
- Only unexpected host seen in the full run:
  `launcher.worldofwarcraft.com/alert` (ambient telemetry, benign).
- No fix loop was needed; the trust-path fallback ladder in 4.3 was not
  exercised.

Cross-check the mitmdump flow list (`~/wow-client-test/mitmdump.log`, or the
`wow-flows.mitm` archive) for any CONNECT/request whose host is not in
the hosts table — that is an endpoint the setup misses.

## 6. Open Questions

Status after the 2026-09-10 run (see 5.2): items 1-3 are settled.

1. **BGS TLS framing** — RESOLVED. The client dials 1119 with TLS and the
   implemented handshake order (TLS first, then banner) works.
2. **Bundle trust path** — RESOLVED for this setup. The patched bundle
   served from `:8000/bnet/bundle` is accepted; the OS-store fallback was
   never needed.
3. **SignatureModulus on 1.13.2** — RESOLVED. The static patch did not
   crash and the client accepted the replacement bundle; the `launch`
   subcommand and OS-store path were not needed.
4. **BGS hostname** — trust worked with the `wowemu.dev` patch; the exact
   dialed BGS hostname is readable from `wow-run-login.pcap` if needed.
5. **Default modulus mismatch** — still open in principle; always pass
   `--rsa-file` explicitly (wow-patcher's default `trinity.rs` matches
   neither the shipped bundle nor TrinityCore's `bnetserver.cert.pem`).

## 7. Troubleshooting

| Symptom | Likely cause | Check |
|---|---|---|
| Login POST fails with TLS error | Leaf not trusted by client (bundle or OS store path not set up) | bundle signature, CA install, `SignatureModulus` patch |
| `BLZ51901015` (0x3F7) | CN comparator: leaf CN does not match the dialed host | leaf `CN` vs `us.wowemu.dev` / `127.0.0.1` |
| bgs-server logs `invalid client banner` | Client not on TLS, or TLS framing differs | `openssl s_client` on 1119; client `Logs/Client.log` |
| `cert_bundle_download_failed` | Bundle not served at the patched URL | `curl :8000/bnet/bundle` |
| `VWC: fail (1)` in synthetic runs | Ticket missing/expired/used | mint a fresh ticket (`dev/ticket.sh`) |
| Client stuck at repair dialog / `CASCRepair.mrk` | Store written by cascette-py rejected; start `Data/data` empty | cascette-py `docs/installation-verification.md` §4 |

## 8. Shutdown

```bash
pkill -x account-server; pkill -x bgs-server
bash dev/db.sh down    # optional; the volume is retained
```

## 9. v2 Client Runs (planned — capture-blocked)

The v2 dialects (game clients 1.15.9+, 1.60.1.x, 2.5.6+, 5.5.4+; desktop app bna
2.50.6) share the TCP/TLS 1119 listener and banner but use different RPCs
and the auth-token flow. Implementation status and gaps:
[`PLAN.md`](../PLAN.md) §A/§B. Capture procedure:
`management/src/reverse-engineering/wow-classic/v2-capture-run.md`.

### 9.1 Install inventory (verified 2026-12-26)

The modern installs live in the wow-classic wine prefix:
`~/.wine-prefixes/wow-classic/drive_c/Program Files (x86)/World of Warcraft/`.

| Directory | Client | Install | Executable |
|---|---|---|---|
| `_classic_era_` | WoW Classic Era | 1.15.9.71313 | `WowClassic.exe` |
| `_anniversary_` | WoW Burning Crusade Anniversary | 2.5.6.71321 | `WowClassic.exe` |
| `_classic_` | WoW Classic MoP | 5.5.4.71317 | `WowClassic.exe` |
| `_forever_` | WoW Forever | 1.60.1.71619 | `Wow.exe` |

Build numbers are readable from the binaries (embedded version strings):

```bash
BASE="$HOME/.wine-prefixes/wow-classic/drive_c/Program Files (x86)/World of Warcraft"
strings -a "$BASE/_forever_/Wow.exe" \
  | grep -oE '^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]{4,5}$' | sort -u
```

The installs auto-update — re-read the versions before each run; the
table above is a snapshot, not a contract. Tavern's realm tuple table
covers all four builds (`realm_version_maps_builds`).

Spare installers, not currently installed:
`~/Downloads/battle.net/wow_classic/` (1.13.2.31650 through 5.5.3.66290 —
the 1.13.x harness source of §4.2) and `~/Downloads/battle.net/wow_classic_era/`
(era-line installers 1.13.7.38704 through 1.15.8.64272).

### 9.2 Run order (PLAN §D2)

1. **Synthetic v2 client** over WebSocket (and TCP), asserting exact
   frame bytes for the §A1–§A5 flows. Not built yet (PLAN §D1).
2. **Real 1.13.2 client** — the unchanged baseline (§2–§5 above); must
   keep passing after every v2 change. Harness prefix: rebuild per §4.
3. **Real 1.15.9 client** (`_classic_era_`) — first v2 build; confirms
   the dialect boundary and the browser leg / post-TLS framing.
4. **Real 1.60.1 Forever client** (`_forever_`) — full login → realm
   list → realm-join handoff over raw TCP 1119; capture per
   `v2-capture-run.md`.
5. **Real bna 2.50.6 desktop client** — logon + session flow over
   WebSocket. PLAN §B (SessionService v2 shapes + listener pushes) has
   landed; the acceptance run remains.
6. ~~**Descriptor extraction** for the live Forever build and 5.5.4.70032
   — confirm the v2 service/method sets and realm tuples.~~ **Done
   2026-12-26**: 71619 extracted (`protobuf-decompiler/output/
   1.60.1.71619.windows-win64/`, 137 protos) and verified byte-identical
   to 70245 for every service tavern implements; all service hashes
   recompute from the embedded descriptor names. 70032 was verified
   earlier.

The live builds (71313/71619/71317) are newer than the descriptor-verified
ones (69722/70245/70032); each run confirms the dialect facts on the build
that will actually play. 71619's descriptors are now extracted, so the
descriptor-level facts hold on the installed Forever build; the live
client runs still confirm the transport/token behavior.

### 9.3 Capture checklist (per run)

- [ ] Re-read the install build (§9.1) and record it in the run notes.
- [ ] BGS-side frames: record LogonRequestV2, the OnExternalChallenge
      payload (exact URL and parameter names), the browser requests it
      triggers, the token presentation (VerifyAuthToken vs direct
      OnLogonComplete), and LogonCompleteNotification. Protobuf BGS
      decoding needs the decoder that does not exist yet (PLAN §C4) —
      record hex and lengths until then.
- [ ] Post-TLS framing on 1119 for v2 (banner + multiplexing unverified).
- [ ] Realm-side traffic (post-join): `tiamat detect` on the pcap. Build
      profiles for the live builds are pending; the ymir reference path
      is closed (tiamat `docs/adding-a-build.md`).
- [ ] Save pcaps and client logs (`Logs/Client.log`) beside the run
      notes; feed findings back into PLAN §A1/§A2 and management
      `bgs-dialects.md`.
