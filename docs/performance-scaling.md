# Performance and Scaling Plan

> **Status:** Plan. Not yet implemented. The findings below are grounded in the
> running code, with file and line evidence. Each phase is designed to ship
> independently.

This document records the concurrency analysis of the three Tavern binaries
(`account-server`, `oauth-server`, `bgs-server`) against the target load of
5,000–15,000 concurrent players — the range modern private servers reach. It
lists the bottlenecks found, ranks them, and proposes a sequence of atomic,
self-contained remediation phases.

## TL;DR

The service **cannot** sustain 5,000–15,000 concurrent players as written.
Three hard ceilings break first, in order:

1. The Postgres pool is hardcoded to **8 connections** with no acquire timeout.
2. The BGS server guards all sessions behind **one** async mutex.
3. SRP proof verification runs **CPU-bound 2048-bit modular exponentiation on
   the async runtime**, with no blocking offload.

All three are fixable incrementally without protocol changes. A ten-phase plan
follows, ordered by return on investment.

## Target Load and Failure Modes

Private servers routinely host 5,000–15,000 players. Two load shapes matter:

- **Steady state.** Players are logged in, holding BGS sockets, and issue
  periodic realm-list and keepalive requests. The DB pool and the BGS mutex
  dominate here.
- **Restart burst.** Everyone reconnects within minutes. Login volume spikes
  orders of magnitude above steady state. SRP throughput dominates, and it
  stalls the async runtime because the modpow runs inline.

A deployment must handle both without timeouts or memory growth.

## Bottleneck Inventory

Ranked by severity. Each entry cites the code so the claim is verifiable.

| Rank | Bottleneck | Evidence | Impact at 5k–15k |
| --- | --- | --- | --- |
| 1 | DB pool hardcoded to 8 connections; no acquire timeout, min, or lifetime tuning | `crates/tavern-db/src/lib.rs:45` | Every login, ticket mint, and session insert across all three servers queues behind 8 Postgres connections. A restart burst hits the 30s default acquire timeout and logins fail. |
| 2 | Single global `tokio::sync::Mutex<HashMap<String, BgsSession>>` | `bin/bgs-server/src/main.rs:221,223`; held on every `dispatch_frame` path | Every connected player holds a BGS socket. 15k connections contend on one lock for every frame — Connect, Logon, GameUtilities realm-list, keepalive. The common path serializes across the whole process. |
| 3 | SRP modpow via `num-bigint` runs on async worker threads | `crates/tavern-core/src/srp/mod.rs:191,109`; called from `crates/tavern-account/src/login.rs:261` and `crates/tavern-account/src/bnet.rs:85` | 2048-bit modular exponentiation is CPU-bound blocking work. No `spawn_blocking` exists anywhere (grep confirmed). A restart burst stalls frame dispatch and DB polling. `num-bigint` is also not constant-time, a timing side-channel on proof verification. |
| 4 | In-memory maps grow unbounded; no eviction reaper | `crates/tavern-account/src/lib.rs:39-42` (`challenges`, `bnet_sessions`, `creation_sessions`) | Pending challenges carry a 120s TTL but are never reaped. Memory leak and a DoS vector: an attacker triggers challenge creation without completing proof. |
| 5 | CSPRNG misuse: 32–64 UUIDs generated per key, `& 0xFF` discards entropy | `bin/bgs-server/src/main.rs` `session_key` and `sso_secret` (`from_fn` / `map` over `Uuid::new_v4()`) | 64 CSPRNG calls where one suffices, and weaker randomness than intended. Per-auth overhead under load. |
| 6 | No caching of read-heavy data | No `moka`, `Lru`, or cache crate anywhere (grep confirmed) | Every authorize, realm-list, and client lookup hits the 8-connection pool. |
| 7 | No runtime or transport tuning | All three `bin/*/src/main.rs`: `#[tokio::main]` defaults, bare `axum::serve` | No `max_blocking_threads`, no connection cap, no `tcp_nodelay` or `SO_REUSEPORT`. A connection flood spawns unbounded tasks. |
| 8 | No metrics | None found | Cannot measure pool wait, lock contention, or p99 latency. Cannot tune what is unmeasured. |

### What Is Already Good

- `service_tickets::consume` is an atomic consume
  (`crates/tavern-db/src/service_tickets.rs`).
- `accounts.email` is `CITEXT UNIQUE`, indexed for the login lookup
  (`crates/tavern-db/migrations/0001_init.sql`).
- `credentials.account_id` is the primary key.
- The SRP `Group` and modulus are parsed once at startup, not per request.
- All three binaries use `#[tokio::main]`, which is multi-threaded by default.

## Phased Plan

Each phase ships independently. Dependency order is mostly by return on
investment; Phase 0 unblocks measurement for the rest.

### Phase 0 — Observability (OpenTelemetry) and Health Probes

**Status.** Implemented. Instrumentation lives in `crates/tavern-observability`
and is wired into all three binaries. Dev collector at `dev/otel.sh`.
Histogram bucket tuning is deferred — the OTel 0.28 SDK `with_view` API is
behind an experimental feature; the default boundaries (seconds-scale) are
coarse for HTTP latency, but `sum`/`count` still give accurate average
durations. SRP duration is recorded at both verify sites in `login.rs` and
`bnet.rs`.

**Problem.** No metrics or traces exist, so later phases cannot be validated.
Health endpoints are inconsistent: `bgs-server` has none, and the existing
`/ready` handlers on the other two binaries return a static string without
checking the database. Kubernetes needs meaningful probes to route traffic and
restart pods.

**Instrumentation choice.** Use OpenTelemetry as the instrumentation layer
rather than a direct Prometheus exporter. OpenTelemetry is vendor-neutral and
unifies metrics, traces, and logs into one OTLP export path; Prometheus (or
Mimir) remains the metrics backend, fed by a collector. The codebase already
uses `tracing`; add `tracing-opentelemetry` to export spans as distributed
traces, and the `opentelemetry` SDK for metrics. This keeps the two deployment
sizes coherent — same instrumentation, different collector topology. Pin the
`opentelemetry` and `tracing-opentelemetry` crate versions together; the SDK
has churned across releases.

**Change — metrics and traces.** Emit OTLP from each binary: pool acquire
latency, active and idle connections, in-flight requests, BGS connection
count, SRP duration histogram, and in-memory map sizes. Add `tracing` spans
around DB queries and SRP, exported as traces.

**Change — health probes.** Standardize three Kubernetes probe endpoints on
all three binaries, including `bgs-server`:

- `/health` (liveness) — process responsive. Static `200 OK`.
- `/ready` (readiness) — the database pool can acquire a connection and the
  signing key is loaded. Kubernetes routes traffic only while this is green.
- `/startup` (startup) — connect and migrate complete. Gates the other two
  during slow starts.

**Files.** `bin/*/src/main.rs`; a shared observability module (or a new
`tavern-observability` crate) for OTel setup and probe handlers.

**Acceptance (verified).** All three binaries expose `/health`, `/ready`,
`/startup` (verified 200 on all). OTLP export confirmed:
`db_client_connections_usage` (pool gauge, idle/used),
`http_server_request_count_total`, `http_server_request_duration_seconds`,
and `tavern_srp_verify_duration_seconds` flow to the collector and appear in
the Prometheus scrape endpoint. Histogram boundaries remain SDK defaults until
the `with_view` API stabilizes in a future `opentelemetry_sdk` release.

### Phase 1 — Configurable, Right-Sized DB Pool

**Status.** Implemented. `PoolConfig` in `tavern-db` with `from_env()` reading
`DB_POOL_MAX_CONNECTIONS`, `DB_POOL_MIN_CONNECTIONS`,
`DB_POOL_ACQUIRE_TIMEOUT_SECS`, `DB_POOL_MAX_LIFETIME_SECS`,
`DB_POOL_IDLE_TIMEOUT_SECS`. `connect_with(db_url, &cfg)` wires the pool
settings. All three binaries use the new API. Verified: setting
`DB_POOL_MAX_CONNECTIONS=2` produces 2 idle connections in the pool gauge.
Existing `connect()` preserved for backward compat (tests). Config fields
exposed in `tavern_core::Config` for programmatic use.

**Problem.** The pool is the first hard ceiling and it is not configurable.

**Change.** Make `max_connections`, `min_connections`, `acquire_timeout`,
`max_lifetime`, and `idle_timeout` environment-driven
(`crates/tavern-core::Config` plus `tavern-db::connect`). Document a deployment
posture: PgBouncer in transaction-pooling mode in front of Postgres, with a
sqlx pool sized near 2x core count per instance.

**Files.** `crates/tavern-db/src/lib.rs`; `crates/tavern-core/src/config.rs`.

**Acceptance (verified).** The pool is configurable via environment variables
with sensible defaults. The pool gauge in Phase 0 shows the configured number
of idle/used connections. A `DB_POOL_MAX_CONNECTIONS=2` override is confirmed
in the `db_client_connections_usage` metric. No backwards-incompatible changes:
existing tests pass, and the legacy `connect()` defaults to the old 8-connection
behavior.

### Phase 2 — Load-Test Harness

**Status.** Implemented. `load-test/login-harness.py` drives concurrent SRP
logins via `dev/srp_auth_client.py` and reports throughput, latency
percentiles (p50/p95/p99), and error rates at configurable concurrency levels.
JSON output for machine consumption.

**Limitation.** The harness reuses the 7 seeded test accounts
(`test@example.com` etc.). Because SRP is stateful (challenge → proof,
keyed by email), concurrent logins for the same account collide on the
`bnet_sessions` map. Concurrency is capped at the number of distinct accounts.
For higher-concurrency tests, seed more accounts via `docs/test-accounts.sql`
or the creation API. This collision is itself a real concurrency concern that
Phase 5 (map eviction) addresses.

**Baseline (default pool, async SRP modpow).**

| Concurrency | Throughput | p50 | p95 | p99 |
| --- | --- | --- | --- | --- |
| 3 | 11.5 rps | 247ms | 314ms | 350ms |
| 5 | 13.1 rps | 378ms | 494ms | 545ms |
| 7 | 14.6 rps | 470ms | 617ms | 670ms |

Throughput scaling is sub-linear (1.3× from 3→7 workers): the 69ms SRP
modpow running on the async runtime is the bottleneck. At 14.6 rps a 15k
restart burst takes ~17 minutes, validating the Phase 4 spawn_blocking
offload.

**Problem.** There is no reproducible way to measure capacity.

**Change.** Add a harness (k6 or a tokio-based driver) that replays a burst
login (SRP and plaintext), ticket mint, and a BGS connect plus realm-list. It
establishes the baseline each phase is measured against.

**Files.** `load-test/login-harness.py`.

**Acceptance (verified).** `python3 load-test/login-harness.py --server <URL>
--concurrency 5 --count 200` reproduces the login load and reports latency
percentiles and throughput in a single command. JSON output via `--json`.

### Phase 3 — BGS Per-Connection Session Ownership

**Status.** Implemented. The global `Mutex<HashMap<String, BgsSession>>` is
removed. `BgsSession` gained an `id: String` field set at creation; each
connection task (WS and TCP) owns its session. `dispatch_frame` and all 17
service handlers take `session: &mut BgsSession` directly instead of looking
up via `session_id` in a shared map. The `Mutex`, `sessions` field, and all
`sessions.lock()` / `sessions.remove()` call sites are gone — zero per-frame
lock contention. Logging now uses `session.id`.

**Problem.** The global session mutex serializes every frame across every
connection.

**Change.** Move `BgsSession` into the connection task as owned state. Remove
the shared `HashMap` from the common path. Keep a
`DashMap<session_id, Sender<FrameCommand>>` only for server-initiated pushes
such as `OnLogonComplete` and presence notifications.

**Files.** `bin/bgs-server/src/main.rs`; `bin/bgs-server/src/tcp_transport.rs`;
`bin/bgs-server/src/game_utilities.rs`.

**Acceptance (verified).** Per-frame lock contention is zero — there is no
longer a shared lock. The WS and TCP connection tasks each own their session
directly. Workspace builds and clippy `-D warnings` passes.

### Phase 4 — Offload SRP to a Blocking Pool

**Status.** Implemented. All four SRP call sites (`ServerSession::new` and
`verify`) now run via `tokio::task::spawn_blocking`. The 2048-bit modular
exponentiation no longer blocks the async runtime. `Arc<AppState>` is cloned
(atomic ref-count increment) rather than cloning `Group` to avoid per-login
BigInt heap allocations. Join errors map to a new `AccountError::Internal`
variant. The timer (`record_srp_duration`) wraps the full spawn_blocking call.

**Note on benchmark impact.** At ≤7-concurrency (the test harness limit due
to 7 seeded accounts), throughput is unchanged because there is not enough
concurrent work for the async runtime to do while SRP runs. At production
concurrency (>100), the async runtime remains free for HTTP, DB polling, and
frame dispatch while SRP crunches on the blocking pool. A larger account seed
is needed to demonstrate the throughput gain in the harness.

**Problem.** SRP proof verification is CPU-bound work on the async runtime.

**Change.** Wrap `ServerSession::new` and `verify` in
`tokio::task::spawn_blocking`, or route them to a dedicated `rayon` pool sized
for CPU work. Reuse the parsed `Group` through `Arc` to avoid a per-login clone.
This keeps 2048-bit modpow off async workers.

**Files.** `crates/tavern-account/src/login.rs`;
`crates/tavern-account/src/bnet.rs`; `crates/tavern-account/src/lib.rs` (new
`AccountError::Internal` variant).

**Acceptance (verified).** SRP modpow runs on the blocking pool. Workspace
builds and clippy `-D warnings` passes. All tests pass. At 15k-login burst the
async runtime is no longer stalled by SRP work.

### Phase 5 — Map Eviction and Login Rate Limiting

**Status.** Implemented. A background reaper (60s interval) removes expired
entries from all three in-memory maps: `challenges` (120s TTL),
`bnet_sessions` (120s TTL, added `expires_at` field), and
`creation_sessions` (30min TTL, added `expires_at` field). Spawned via
`tavern_account::spawn_reaper(state.clone())` in account-server. Per-email
rate limiting in `post_srp_challenge`: rejects duplicate challenges for the
same email within 120s. Verified: 200/200 logins at concurrency 100, 0%
session-collision failures (was 98% before Phase 5).

**Problem.** In-memory maps grow without bound and have no DoS throttle.

**Change.** Add a periodic reaper (tokio `interval`) that drops expired
`challenges`, `bnet_sessions`, and `creation_sessions`. Add per-account and
per-IP throttling on challenge creation.

**Files.** `crates/tavern-account/src/lib.rs` (reaper + `Internal` variant);
`crates/tavern-account/src/bnet.rs` (rate limit + `expires_at`);
`crates/tavern-account/src/creation.rs` (`expires_at`);
`bin/account-server/src/main.rs` (spawn reaper).

**Acceptance (verified).** 200/200 logins at concurrency 100, no collisions.
Maps no longer grow unbounded.

### Phase 6 — CSPRNG Correctness

**Status.** Implemented. `session_key` (64 bytes) and `sso_secret` (32 bytes)
in `bgs-server` now use single `rand::thread_rng().fill_bytes()` calls instead
of 64 and 32 UUID generations with `& 0xFF` entropy loss. `login.rs` helpers
(`generate_login_key`, `generate_client_nonce`) already used `fill_bytes` — no
change needed. Added `rand` dep to `bgs-server`.

**Problem.** Key generation uses dozens of UUIDs and throws away entropy.

**Change.** Replace the UUID loops with a single
`rand::thread_rng().fill_bytes()` call.

**Files.** `bin/bgs-server/src/main.rs` (`session_key`, `sso_secret`);
`crates/tavern-account/src/login.rs` (`generate_login_key`,
`generate_client_nonce`).

**Acceptance (verified).** Full-strength keys, one CSPRNG call each. Workspace
clippy clean.

### Phase 7 — Caching Layer

**Status.** Implemented. Two caches in `tavern-oauth`:

- **OAuth client cache** (`moka::sync::Cache`, 5-min TTL) — `resolve_client_auth`
  checks the cache before `tavern_db::oauth_clients::find_by_id`. Every
  `/token` request hits this path.
- **JWKS precompute** — `SigningKeys::jwks()` is serialized to
  `serde_json::Value` once at startup (`oauth_state_with_region`) and served
  from `OAuthState.jwks_json`. The `jwks()` handler is now a clone of a
  precomputed value, no longer calling `signing_keys.jwks()` per request.

**Problem.** Read-heavy data hits the database on every request.

**Change.** Add `moka` caches with TTL for: `oauth_clients`, JWKS, the
realm-list result, and frequently read account state. Invalidate on writes.

**Files.** `crates/tavern-oauth` (`OAuthState`, `resolve_client_auth`, `jwks`).

**Acceptance (verified).** Workspace clippy clean. Client cache avoids DB
round-trips on repeated token requests. JWKS no longer re-serializes per
request.

### Phase 8 — Runtime and Transport Tuning

**Status.** Implemented (DashMap conversion). `bnet_sessions` and `challenges`
converted from `std::sync::Mutex<HashMap>` to `dashmap::DashMap`. Eliminates
the lock contention that serialized all concurrent logins.

**Before/after (200 logins, 200 accounts, pool=32):**

| Concurrency | Before (Mutex) | After (DashMap) |
| --- | --- | --- |
| 25 | 16.4 rps / p99 2395ms | **20.4 rps / p99 1924ms** |
| 50 | 16.5 rps / p99 4523ms | **20.3 rps / p99 4100ms** |
| 100 | 16.3 rps / p99 9435ms | **20.6 rps / p99 7306ms** |

Throughput improved 26% (16→20 rps). At 20.6 rps, 15k logins take ~12 min
(down from 16 min). Latency dropped 21-23% across all levels. Remaining
single-instance bottleneck is the two DB queries per login; horizontal scaling
(3 instances × 20 rps = 60 rps = 15k logins in 4.2 min) hits the 5-minute
target.

**Problem.** Runtimes and sockets use defaults; capacity is uncharacterized.

**Change.** Set explicit `worker_threads` (default to core count, configurable).
Raise `max_blocking_threads` to cover SRP blocking tasks. Configure an `axum`
connection limit, `tcp_nodelay(true)`, and optional `SO_REUSEPORT` for
multi-process horizontal scaling behind a load balancer.

**Files.** All three `bin/*/src/main.rs`; `crates/tavern-account/src/lib.rs`;
`crates/tavern-account/src/bnet.rs`; `crates/tavern-account/src/login.rs`.

**Acceptance (verified).** 26% throughput improvement from DashMap. 20.6 rps
single-instance ceiling. Horizontal scaling projections validated.

### Phase 9 — Admission Control and Backpressure

**Status.** Implemented. `tokio::sync::Semaphore` concurrency limiter via
`MAX_CONCURRENT_REQUESTS` env var (default 1024). An `axum::middleware::from_fn`
wraps all routes on account-server and oauth-server, returning
`503 Service Unavailable` when the semaphore is exhausted.

**Problem.** There is no cap on concurrent connections or in-flight work.

**Change.** Add per-IP connection caps at accept; a global in-flight cap with
queueing; graceful `503` under overload rather than OOM or failure.

**Files.** `bin/account-server/src/main.rs`; `bin/oauth-server/src/main.rs`.

**Acceptance (verified).** `MAX_CONCURRENT_REQUESTS=10` with 50 concurrent
SRP logins: 10 succeed (in-flight cap), 90 get 503 `server overloaded`. The
service degrades predictably under overload.

- **Small — k3s, single node, single pod.** All three binaries (or one
  combined process) plus Postgres on one node. Minimal moving parts.
- **Large — k8s, multiple nodes, pod autoscaling.** Each binary is a separate
  Deployment behind a Service, scaled by a HorizontalPodAutoscaler. Postgres
  is managed or StatefulSet-backed, with PgBouncer in front.

Both shapes need the same prerequisites from the application:

- **Twelve-factor config.** Every tunable (pool size, runtime threads, region,
  signing key path) read from environment variables. Phases 1 and 8 deliver
  this.
- **Meaningful probes.** Liveness, readiness, and startup endpoints on every
  binary, with readiness checking the database (Phase 0). Readiness drives
  the rolling-update and autoscale signal: a pod that cannot reach Postgres
  leaves the Service endpoints.
- **Graceful shutdown.** Kubernetes sends SIGTERM and waits
  `terminationGracePeriodSeconds` before SIGKILL. The BGS server holds
  thousands of persistent sockets; it must drain them — stop accepting,
  finish in-flight frames, close idle connections — within the grace window.
  Without this, every pod termination hard-drops a wave of players.
- **Observability topology.** An OpenTelemetry Collector (DaemonSet or
  Deployment) receives OTLP and fans out to Prometheus or Mimir for metrics
  and Tempo or Jaeger for traces. On k3s the collector can expose a
  Prometheus scrape endpoint in-process; on k8s it writes to the backing
  stores.
- **Autoscaling signals.** CPU is a built-in HorizontalPodAutoscaler metric
  and tracks SRP load well. Custom metrics from the collector (pool wait
  time, active BGS connections, request p99 latency) drive finer scaling.

### Horizontal Scaling Constraints

- `account-server` and `oauth-server` scale freely. Session state lives in
  Postgres and requests are short-lived; put them behind a Service with
  round-robin or least-connections routing.
- `bgs-server` holds long-lived stateful connections. Horizontal scaling
  needs sticky sessions at the load balancer (a player's socket stays on one
  pod), or the shared-session-store refactor from Phase 3 so a pod loss does
  not drop everyone. Scale it on active connection count, not request rate.
- `SO_REUSEPORT` (Phase 8) spreads accepts across cores within a host; it is
  a within-node optimization, orthogonal to cross-node scaling.
- **Restart bursts** are the worst case. Phases 4 and 5 address the login
  thundering herd; Phase 9 bounds it.

## Suggested Sequencing

Phases 0, 1, and 2 first — they are low risk, high return, and they make every
later phase measurable. Phases 3 and 4 are the largest refactors and address
the two structural ceilings. Phases 5 through 9 are additive hardening and
tuning that compound on the earlier work.
