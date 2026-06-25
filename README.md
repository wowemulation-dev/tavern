# The Tavern

A Rust replacement for Blizzard's Battle.net account services, built for the
digital preservation of retired World of Warcraft Classic client builds.

<div align="center">

[![Discord](https://img.shields.io/discord/1394228766414471219?logo=discord&style=flat-square)](https://discord.gg/Jj4uWy3DGP)
[![License](https://img.shields.io/badge/license-AGPL--3.0-blue.svg)](LICENSE)
![Status](https://img.shields.io/badge/status-MVP_complete-brightgreen.svg)

</div>

The Tavern lets you run your own account and authentication server so that
abandoned WoW Classic clients can still log in and play. It targets the Classic
re-release client lines — Vanilla, The Burning Crusade, Wrath of the Lich King,
and Cataclysm Classic — up to defined build cutoffs (see [Supported Client
Builds](#supported-client-builds)).

The Tavern is part of the [wowemulation-dev][org] collection of free and
open-source World of Warcraft server components. It is independent of, and not
affiliated with, Blizzard Entertainment.

> **Status:** MVP complete (Milestones 0–13). Two runnable services:
> `oauth-server` and `account-server`. Browser login, OAuth/OIDC, game-client
> bnet login, account registration, management API, and SSR UI are functional.
> Browser-side SRP JS (M14) and the full creation flow (M15) are next.
> See [`docs/plan.md`](docs/plan.md).

## Supported Client Builds

Tavern's preservation target is the set of World of Warcraft Classic client
builds listed below. All builds in each line, up to and including the cutoff,
are in scope; later builds and other client lines are not.

| Client line           | Recreates                    | Build cutoff |
| --------------------- | ---------------------------- | ------------ |
| 1.13.x (2019 to 2021) | Vanilla, 2005 (v1.12)        | 39692        |
| 1.14.x (2021 to 2023) | Vanilla, 2005 (v1.12)        | 51535        |
| 2.5.x through 2.5.4   | The Burning Crusade, 2007    | 44833        |
| 3.4.x through 3.4.4   | Wrath of the Lich King, 2008 | 61581        |
| 4.4.x through 4.4.2   | Cataclysm, 2010              | 60895        |

Build numbers are the values reported by the client at its login screen and
catalogued at [warcraft.wiki.gg][public-builds].

## What It Preserves

The Tavern exists to keep the retired client builds listed above playable.
These builds, as originally released, have been superseded by Blizzard's
current live offerings; the Tavern preserves them.

The Tavern does not target, and is not intended for use with:

- Any build above the cutoffs listed in
  [Supported Client Builds](#supported-client-builds).
- Any client version Blizzard currently serves. As of June 2026, that includes
  Classic Era (1.15.x), the Wrath-based Titan Reforged service (3.80.x), Mists
  of Pandaria Classic (5.5.x), the Burning Crusade Classic Anniversary Edition
  (2.5.5), and retail World of Warcraft / Midnight (12.0.x).
- Live Blizzard services or any environment where Blizzard currently provides
  authentication.

The intent is preservation of retired client builds, not circumvention of any
active commercial offering.

## What It Provides

The Tavern provides two services that replace `account.battle.net` and
`oauth.battle.net`:

- **OAuth/OIDC provider** (`oauth-server`) — Discovery, RS256 token signing
  (JWT), JWKS, authorization code flow with PKCE, client credentials,
  refresh tokens, RFC 8693 token-exchange (desktop app), introspection,
  userinfo. Validated against real Battle.net captures.
- **Account service** (`account-server`) — Browser SRP6a login (two-step
  form-encoded, SSO cookies), game-client bnet login (`LoginForm` envelope
  with dual proof schemes: BnetSRP6v2 + plaintext `sha_pass_hash`),
  registration, session management (SESSIONID + XSRF cookies),
  management API (/api/*), and SSR UI (login page, dashboard).

Currently implemented grant types:

- `authorization_code` (with PKCE)
- `refresh_token`
- `client_credentials` (with Basic auth)
- `urn:ietf:params:oauth:grant-type:token-exchange` (desktop app M2M)

Out of scope:

- Game world, realm emulation, and gameplay systems. Those belong to a realm
  server, not an account service.
- Any client version Blizzard currently serves, or any build above the
  supported cutoffs. See [What It Preserves](#what-it-preserves).

## How It Works

Tavern runs two services sharing one Postgres database:

- `oauth-server` at `oauth.wowemu.dev` — OAuth/OIDC endpoints. Access tokens
are RS256 JWTs. Refresh tokens are opaque and stored.
- `account-server` at `account.wowemu.dev` — Browser login, game-client bnet
login, account registration, management API, SSR UI.

Game clients log in over `/bnetserver/login/` with a `LoginForm` envelope,
choosing a password-proof scheme based on their generation: Vanilla 1.13/1.14
uses plaintext (`sha_pass_hash`); TBC/WotLK/Cata Classic use BnetSRP6v2.
Every login mints an opaque service ticket stored in the database.

The Battle.net desktop app (Phoenix) authenticates via BGS and exchanges its
session JWT at the token-exchange endpoint for a DPLT platform token.

BGS v1 WSS transport (`bgs-auth`) is deferred to post-MVP.

## For Developers

### Tech Stack

- Language: Rust (stable, edition 2024).
- Toolchain management: [mise][mise].
- Linting: `cargo clippy` and the configured markdownlint rules.

### Development

Prerequisites are installed with mise:

```bash
mise install
```

Start the dev database (requires `podman`):

```bash
bash dev/db.sh restart
```

Run the servers:

```bash
# OAuth provider (oauth.wowemu.dev)
DATABASE_URL=postgres://tavern:tavern@localhost:5432/tavern \
  cargo run -p oauth-server

# Account service (account.wowemu.dev)
DATABASE_URL=postgres://tavern:tavern@localhost:5432/tavern \
  BIND_ADDR=127.0.0.1:8081 \
  cargo run -p account-server
```

The oauth-server ships with a demo signing key at `keys/signing.pem`.
It logs a warning if used in production — see `keys/README.md` for how
to generate a production key.

Run tests and lint:

```bash
cargo test --workspace
cargo clippy --workspace -- -D warnings
```

### Protocol Details

For implementation details, see the documentation:

- [OAuth / OIDC Implementation](docs/oauth-oidc-implementation.md)
- [Protocol Overview](docs/protocol-overview.md)

## License

This project is for educational and preservation purposes, and licensed under
the terms of the Affero General Public License, version 3.0 or later.

[LICENSE.md](LICENSE.md) contains the full license text along with your rights
and duties.

[org]: https://github.com/wowemulation-dev
[mise]: https://mise.jdx.dev/
[public-builds]: https://warcraft.wiki.gg/wiki/Public_client_builds

---

**Note**: This project is not affiliated with Blizzard Entertainment. It is an
independent implementation based on reverse engineering by the World of Warcraft
emulation community.
